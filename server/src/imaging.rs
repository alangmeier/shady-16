//! Decoding and encoding between files and `shady_core::Image`.

use std::io::Cursor;

use exif::experimental::Writer;
use exif::{Field, In, Tag, Value};
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::codecs::webp::WebPEncoder;
use image::metadata::Orientation;
use image::{
    DynamicImage, ExtendedColorType, ImageDecoder, ImageEncoder, ImageFormat, ImageReader, Limits,
    RgbImage,
};
use rawler::decoders::RawDecodeParams;
use rawler::formats::tiff::reader::TiffReader;
use rawler::formats::tiff::{GenericTiffReader, IFD};
use rawler::imgop::develop::{ProcessingStep, RawDevelop};
use rawler::rawsource::RawSource;
use rawler::tags::TiffCommonTag;
use serde::Deserialize;
use shady_core::{resize_to_fit, srgb8_to_fit, Image};

use crate::metadata::{field, to_exif_block};

/// Formats Shady 16 can export.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    #[default]
    Jpeg,
    Png,
    /// Lossless WebP (the encoder has no lossy mode).
    Webp,
    Tiff,
}

impl Format {
    pub fn content_type(self) -> &'static str {
        match self {
            Self::Jpeg => "image/jpeg",
            Self::Png => "image/png",
            Self::Webp => "image/webp",
            Self::Tiff => "image/tiff",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Jpeg => "jpg",
            Self::Png => "png",
            Self::Webp => "webp",
            Self::Tiff => "tif",
        }
    }
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum DecodeError {
    #[error(
        "{megapixels} megapixels is more than this server's limit of {limit} (max_megapixels)"
    )]
    TooLarge { megapixels: u64, limit: u32 },
    #[error("{0}")]
    Unsupported(String),
}

impl DecodeError {
    fn unsupported(e: impl std::fmt::Display) -> Self {
        Self::Unsupported(e.to_string())
    }
}

/// Refuses images above `max_megapixels`. A small file can hold a huge image, so this has to
/// happen before its pixels are decoded.
fn check_size(width: u64, height: u64, max_megapixels: u32) -> Result<(), DecodeError> {
    let pixels = width.saturating_mul(height);
    if pixels > u64::from(max_megapixels) * 1_000_000 {
        return Err(DecodeError::TooLarge {
            megapixels: pixels.div_ceil(1_000_000),
            limit: max_megapixels,
        });
    }
    Ok(())
}

/// A decoded photo, before the conversion to the core's much larger pixels.
pub enum Decoded {
    Srgb8(RgbImage),
    /// Camera RAW.
    Linear(Image),
}

impl Decoded {
    pub fn into_image(self) -> Image {
        match self {
            Self::Srgb8(rgb) => Image::from_srgb8(rgb.width(), rgb.height(), rgb.as_raw()),
            Self::Linear(img) => img,
        }
    }

    /// Same as [`resize_to_fit`] on [`into_image`](Self::into_image), but faster.
    pub fn to_fit(&self, max_side: u32, threads: usize) -> Image {
        match self {
            Self::Srgb8(rgb) => {
                srgb8_to_fit(rgb.width(), rgb.height(), rgb.as_raw(), max_side, threads)
            }
            Self::Linear(img) => resize_to_fit(img, max_side, threads),
        }
    }
}

/// Decodes any supported file of up to `max_megapixels`, camera RAW included, applying its
/// orientation so the image is upright.
pub fn decode(bytes: &[u8], max_megapixels: u32) -> Result<Decoded, DecodeError> {
    // Most RAW formats are TIFF containers, and the TIFF decoder would happily return their
    // small embedded preview. So anything that is not plainly JPEG, PNG or WebP goes to the RAW
    // decoder first, and falls back to the ordinary decoders if it is not a camera file.
    if !is_common_format(bytes) {
        match decode_raw(bytes, max_megapixels) {
            Err(DecodeError::Unsupported(_)) => {}
            result => return result.map(Decoded::Linear),
        }
    }
    decode_common(bytes, max_megapixels)
}

fn is_common_format(bytes: &[u8]) -> bool {
    matches!(
        image::guess_format(bytes),
        Ok(ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP)
    )
}

/// JPEG, PNG, WebP and TIFF through the `image` crate.
#[allow(clippy::field_reassign_with_default)] // `Limits` is non-exhaustive.
fn decode_common(bytes: &[u8], max_megapixels: u32) -> Result<Decoded, DecodeError> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(DecodeError::unsupported)?;
    // Enough for 16 bits per channel with alpha. The default cap rejects large panoramas.
    let mut limits = Limits::default();
    limits.max_alloc = Some(u64::from(max_megapixels) * 1_000_000 * 8);
    reader.limits(limits);

    let mut decoder = reader.into_decoder().map_err(DecodeError::unsupported)?;
    let (width, height) = decoder.dimensions();
    check_size(width.into(), height.into(), max_megapixels)?;
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(decoder).map_err(DecodeError::unsupported)?;
    img.apply_orientation(orientation);

    Ok(Decoded::Srgb8(img.into_rgb8()))
}

/// Camera RAW (CR2, CR3, NEF, ARW, DNG, RAF, ORF, RW2, ...) through `rawler`: demosaic, white
/// balance from the camera, camera matrix to linear sRGB primaries, default crop.
fn decode_raw(bytes: &[u8], max_megapixels: u32) -> Result<Image, DecodeError> {
    // A parser bug on a malformed file must not take a worker thread down with it.
    std::panic::catch_unwind(|| decode_raw_inner(bytes, max_megapixels))
        .unwrap_or_else(|_| Err(DecodeError::unsupported("RAW decoder panicked")))
}

fn decode_raw_inner(bytes: &[u8], max_megapixels: u32) -> Result<Image, DecodeError> {
    let source = RawSource::new_from_slice(bytes);
    // Most RAW files are TIFF containers that state their size up front.
    if let Ok(tiff) = GenericTiffReader::new(&mut source.reader(), 0, 0, None, &[]) {
        for ifd in tiff.chains() {
            check_ifd_size(ifd, max_megapixels)?;
        }
    }
    let decoder = rawler::get_decoder(&source).map_err(DecodeError::unsupported)?;
    let params = RawDecodeParams::default();
    let raw = decoder
        .raw_image(&source, &params, false)
        .map_err(DecodeError::unsupported)?;
    // The other formats only tell now. `rawler` itself stops at 500 million sensor values of
    // two bytes, and the memory-heavy step is still to come.
    check_size(raw.width as u64, raw.height as u64, max_megapixels)?;
    let orientation = decoder
        .raw_metadata(&source, &params)
        .ok()
        .and_then(|m| m.exif.orientation)
        .and_then(|o| u8::try_from(o).ok())
        .and_then(Orientation::from_exif)
        .unwrap_or(Orientation::NoTransforms);

    // Every default step except the sRGB tone curve: Shady 16 works in linear light.
    let mut develop = RawDevelop::default();
    develop.steps.retain(|step| *step != ProcessingStep::SRgb);
    let developed = develop
        .develop_intermediate(&raw)
        .map_err(DecodeError::unsupported)?;
    drop(raw);
    let mut img = developed
        .to_dynamic_image()
        .ok_or_else(|| DecodeError::unsupported("RAW image has an unexpected layout"))?;
    img.apply_orientation(orientation);

    let rgb = img.into_rgb32f();
    let pixels = rgb
        .pixels()
        .map(|p| [p[0].max(0.0), p[1].max(0.0), p[2].max(0.0)])
        .collect();
    Ok(Image::new(rgb.width(), rgb.height(), pixels))
}

/// Checks every image a TIFF directory describes, nested ones included.
fn check_ifd_size(ifd: &IFD, max_megapixels: u32) -> Result<(), DecodeError> {
    let side = |tag| ifd.get_entry(tag).map_or(0, |e| u64::from(e.force_u32(0)));
    let (width, height) = (
        side(TiffCommonTag::ImageWidth),
        side(TiffCommonTag::ImageLength),
    );
    check_size(width, height, max_megapixels)?;
    ifd.sub_ifds()
        .values()
        .flatten()
        .try_for_each(|sub| check_ifd_size(sub, max_megapixels))
}

/// Encodes to `format`, without metadata. `quality` (1..=100) only affects JPEG.
pub fn encode(img: &Image, format: Format, quality: u8) -> anyhow::Result<Vec<u8>> {
    encode_with_exif(img, format, quality, &[])
}

/// Like [`encode`], with these EXIF fields in the file.
pub fn encode_with_exif(
    img: &Image,
    format: Format,
    quality: u8,
    fields: &[Field],
) -> anyhow::Result<Vec<u8>> {
    let mut out = Vec::new();
    match format {
        Format::Jpeg => write(
            JpegEncoder::new_with_quality(&mut out, quality.clamp(1, 100)),
            img,
            fields,
        )?,
        Format::Png => write(PngEncoder::new(&mut out), img, fields)?,
        Format::Webp => write(WebPEncoder::new_lossless(&mut out), img, fields)?,
        Format::Tiff => out = encode_tiff(img, fields)?,
    }
    Ok(out)
}

fn write(mut encoder: impl ImageEncoder, img: &Image, fields: &[Field]) -> anyhow::Result<()> {
    if !fields.is_empty() {
        encoder.set_exif_metadata(to_exif_block(fields)?)?;
    }
    let color = ExtendedColorType::Rgb8;
    encoder.write_image(&img.to_srgb8(), img.width(), img.height(), color)?;
    Ok(())
}

/// An uncompressed TIFF. Its metadata is not a block of its own but part of the file's directory,
/// so the EXIF writer writes the pixels as well.
fn encode_tiff(img: &Image, fields: &[Field]) -> anyhow::Result<Vec<u8>> {
    const ROWS_PER_STRIP: u32 = 64;
    let pixels = img.to_srgb8();
    let strip_len = img.width() as usize * 3 * ROWS_PER_STRIP as usize;
    let strips: Vec<&[u8]> = pixels.chunks(strip_len).collect();
    let layout = [
        field(Tag::ImageWidth, Value::Long(vec![img.width()])),
        field(Tag::ImageLength, Value::Long(vec![img.height()])),
        field(Tag::BitsPerSample, Value::Short(vec![8; 3])),
        field(Tag::Compression, Value::Short(vec![1])), // None
        field(Tag::PhotometricInterpretation, Value::Short(vec![2])), // RGB
        field(Tag::SamplesPerPixel, Value::Short(vec![3])),
        field(Tag::RowsPerStrip, Value::Long(vec![ROWS_PER_STRIP])),
    ];
    let mut writer = Writer::new();
    layout
        .iter()
        .chain(fields)
        .for_each(|f| writer.push_field(f));
    writer.set_strips(&strips, In::PRIMARY);
    let mut out = Cursor::new(Vec::with_capacity(pixels.len() + 4096));
    writer.write(&mut out, true)?;
    Ok(out.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Far above the images here, for tests that are not about the size limit.
    const MAX_MEGAPIXELS: u32 = 200;

    /// The decoded photo in full, for comparing pixels.
    fn decode(bytes: &[u8], max_megapixels: u32) -> Result<Image, DecodeError> {
        super::decode(bytes, max_megapixels).map(Decoded::into_image)
    }

    fn sample() -> Image {
        let pixels = (0..12 * 8)
            .map(|i| [(i % 12) as f32 / 12.0, (i / 12) as f32 / 8.0, 0.3])
            .collect();
        Image::new(12, 8, pixels)
    }

    #[test]
    fn every_format_round_trips_dimensions() {
        for format in [Format::Jpeg, Format::Png, Format::Webp, Format::Tiff] {
            let bytes = encode(&sample(), format, 90).unwrap();
            let back = decode(&bytes, MAX_MEGAPIXELS).unwrap();
            assert_eq!((back.width(), back.height()), (12, 8), "{format:?}");
        }
    }

    #[test]
    fn lossless_formats_round_trip_pixels() {
        let original = sample();
        for format in [Format::Png, Format::Webp, Format::Tiff] {
            let back = decode(&encode(&original, format, 100).unwrap(), MAX_MEGAPIXELS).unwrap();
            assert_eq!(back.to_srgb8(), original.to_srgb8(), "{format:?}");
        }
    }

    #[test]
    fn plain_tiff_is_not_mistaken_for_raw() {
        // TIFF goes through the RAW decoder first; it must fall back and keep full resolution.
        let bytes = encode(&sample(), Format::Tiff, 100).unwrap();
        assert!(decode_raw(&bytes, MAX_MEGAPIXELS).is_err());
        assert_eq!(
            decode(&bytes, MAX_MEGAPIXELS).unwrap().to_srgb8(),
            sample().to_srgb8()
        );
    }

    #[test]
    fn truncated_raw_like_input_is_an_error_not_a_panic() {
        // TIFF and Canon CR3 (ISO BMFF) signatures with nothing behind them.
        for bytes in [&b"II*\0\x08\0\0\0"[..], &b"\0\0\0\x18ftypcrx "[..]] {
            assert!(decode(bytes, MAX_MEGAPIXELS).is_err());
        }
    }

    #[test]
    fn garbage_is_an_error_not_a_panic() {
        assert!(decode(b"definitely not an image", MAX_MEGAPIXELS).is_err());
        assert!(decode(&[], MAX_MEGAPIXELS).is_err());
    }

    fn too_large(megapixels: u64, limit: u32) -> Option<DecodeError> {
        Some(DecodeError::TooLarge { megapixels, limit })
    }

    #[test]
    fn the_limit_counts_pixels_not_bytes() {
        // Just above one megapixel, a few kilobytes as a file.
        let img = Image::new(1001, 1000, vec![[0.5; 3]; 1_001_000]);
        for format in [Format::Jpeg, Format::Png, Format::Webp, Format::Tiff] {
            let bytes = encode(&img, format, 90).unwrap();
            assert_eq!(decode(&bytes, 1).err(), too_large(2, 1), "{format:?}");
            assert!(decode(&bytes, 2).is_ok(), "{format:?}");
        }
    }

    /// A small uncompressed DNG that says it has this size, with sensor values for 64 x 48.
    fn dng(width: u32, height: u32) -> Vec<u8> {
        const DATA: u32 = 64 * 48 * 2;
        let short = |tag: u16, values: &[u16]| {
            let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
            (tag, 3u16, values.len() as u32, bytes)
        };
        let long = |tag: u16, value: u32| (tag, 4u16, 1u32, value.to_le_bytes().to_vec());
        let ratios = |tag: u16, kind: u16, values: &[u32]| {
            let bytes = values
                .iter()
                .flat_map(|v| [*v, 1])
                .flat_map(u32::to_le_bytes);
            (tag, kind, values.len() as u32, bytes.collect())
        };
        let text = |tag: u16, s: &str| (tag, 2u16, s.len() as u32, s.as_bytes().to_vec());
        let tags = [
            long(254, 0),
            long(256, width),
            long(257, height),
            short(258, &[16]),
            short(259, &[1]),
            short(262, &[32803]),
            text(271, "Test\0"),
            text(272, "Test\0"),
            long(273, 8),
            short(277, &[1]),
            long(278, height),
            long(279, DATA),
            short(33421, &[2, 2]),
            (33422, 1, 4, vec![0, 1, 1, 2]),
            (50706, 1, 4, vec![1, 4, 0, 0]),
            text(50708, "Test\0"),
            ratios(50721, 10, &[1, 0, 0, 0, 1, 0, 0, 0, 1]),
            ratios(50728, 5, &[1, 1, 1]),
            short(50778, &[21]),
        ];
        // Header, sensor values, then the directory and the values too long to fit in it.
        let mut out = b"II*\0".to_vec();
        out.extend((8 + DATA).to_le_bytes());
        out.extend((0..DATA / 2).flat_map(|i| (i as u16 * 20).to_le_bytes()));
        out.extend((tags.len() as u16).to_le_bytes());
        let mut extra_at = out.len() as u32 + tags.len() as u32 * 12 + 4;
        let mut extra = Vec::new();
        for (tag, kind, count, mut value) in tags {
            out.extend(tag.to_le_bytes());
            out.extend(kind.to_le_bytes());
            out.extend(count.to_le_bytes());
            if value.len() <= 4 {
                value.resize(4, 0);
                out.extend(value);
            } else {
                out.extend(extra_at.to_le_bytes());
                value.resize(value.len().next_multiple_of(2), 0);
                extra_at += value.len() as u32;
                extra.extend(value);
            }
        }
        out.extend(0u32.to_le_bytes());
        out.extend(extra);
        out
    }

    #[test]
    fn the_limit_applies_to_raw_files() {
        let img = decode_raw(&dng(64, 48), 1).unwrap();
        assert_eq!((img.width(), img.height()), (64, 48));
        // Were it decoded, 40000 x 30000 would take gigabytes.
        for bytes in [dng(1500, 1000), dng(40_000, 30_000)] {
            assert!(matches!(
                decode(&bytes, 1),
                Err(DecodeError::TooLarge { limit: 1, .. })
            ));
        }
    }
}
