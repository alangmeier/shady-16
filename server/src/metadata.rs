//! The EXIF metadata of exports: what is taken over from the original, and what is corrected.

use std::collections::HashSet;
use std::io::Cursor;
use std::time::{SystemTime, UNIX_EPOCH};

use exif::experimental::Writer;
use exif::{Context, Field, In, Rational, SRational, Tag, Value};
use image::ImageFormat;
use rawler::decoders::{RawDecodeParams, RawMetadata};
use rawler::rawsource::RawSource;

/// The most metadata taken over from an original. JPEG has room for 64 KB in total.
const MAX_BYTES: usize = 60_000;

/// The tags to take over from a file's main directory. In TIFF and RAW files it also describes how
/// the pixels or sensor values are stored, which is not true of the export.
const MAIN_TAGS: [Tag; 14] = [
    Tag::ImageDescription,
    Tag::Make,
    Tag::Model,
    Tag::XResolution,
    Tag::YResolution,
    Tag::ResolutionUnit,
    Tag::Artist,
    Tag::Copyright,
    Tag(Context::Tiff, 0x4746), // Rating
    Tag(Context::Tiff, 0x9c9b), // Title, comment, author, keywords and subject from Windows
    Tag(Context::Tiff, 0x9c9c),
    Tag(Context::Tiff, 0x9c9d),
    Tag(Context::Tiff, 0x9c9e),
    Tag(Context::Tiff, 0x9c9f),
];

/// The tags to leave out from the directory with the photo details.
const DROPPED_EXIF_TAGS: [Tag; 15] = [
    // The camera maker's private data. It often breaks when it is moved.
    Tag::MakerNote,
    // How the original stores its pixels or sensor values.
    Tag::ComponentsConfiguration,
    Tag::CompressedBitsPerPixel,
    Tag::CFAPattern,
    Tag::ColorSpace,
    Tag::Gamma,
    Tag::PixelXDimension,
    Tag::PixelYDimension,
    // Positions in the original, which crops and rotations move.
    Tag::SubjectArea,
    Tag::SubjectLocation,
    // Belong to the modification date, which is a new one.
    Tag::OffsetTime,
    Tag::SubSecTime,
    // A file next to the original.
    Tag::RelatedSoundFile,
    // Empty space, reserved by Windows.
    Tag(Context::Exif, 0xea1c),
    Tag(Context::Exif, 0xea1d),
];

/// The details of a photo that stay true after editing it, such as camera, lens, exposure, date
/// and location.
#[derive(Default)]
pub struct Metadata(Vec<Field>);

impl Metadata {
    /// Reads the metadata of a photo file. `None` if it has none that Shady 16 can read.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let is_common = matches!(
            image::guess_format(bytes),
            Ok(ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP)
        );
        let raw = if is_common { None } else { read_raw(bytes) };
        let fields = raw.or_else(|| read_container(bytes))?;
        let fields = keep_true_details(fields);
        (!fields.is_empty()).then_some(Self(fields))
    }

    /// The EXIF fields for an export of this size, made at `now`.
    pub fn for_export(
        self,
        width: u32,
        height: u32,
        now: SystemTime,
        remove_location: bool,
    ) -> Vec<Field> {
        let mut fields = self.0;
        if remove_location {
            fields.retain(|f| f.tag.context() != Context::Gps);
        }
        if !fields.iter().any(|f| f.tag == Tag::ExifVersion) {
            fields.push(field(
                Tag::ExifVersion,
                Value::Undefined(b"0232".to_vec(), 0),
            ));
        }
        let software = concat!("Shady 16 ", env!("CARGO_PKG_VERSION"));
        fields.extend([
            // The rotation is already applied to the pixels.
            field(Tag::Orientation, Value::Short(vec![1])),
            field(Tag::Software, text(software)),
            field(Tag::DateTime, text(&exif_date(now))),
            field(Tag::OffsetTime, text("+00:00")),
            field(Tag::ColorSpace, Value::Short(vec![1])), // sRGB
            field(Tag::PixelXDimension, Value::Long(vec![width])),
            field(Tag::PixelYDimension, Value::Long(vec![height])),
        ]);
        fields
    }
}

/// Encodes fields as the EXIF block that JPEG, PNG and WebP files embed.
pub fn to_exif_block(fields: &[Field]) -> anyhow::Result<Vec<u8>> {
    let mut out = Cursor::new(Vec::new());
    let mut writer = Writer::new();
    fields.iter().for_each(|f| writer.push_field(f));
    writer.write(&mut out, true)?;
    Ok(out.into_inner())
}

pub fn field(tag: Tag, value: Value) -> Field {
    Field {
        tag,
        ifd_num: In::PRIMARY,
        value,
    }
}

fn text(s: &str) -> Value {
    Value::Ascii(vec![s.as_bytes().to_vec()])
}

/// JPEG, PNG, WebP, TIFF and HEIF. Also most RAW files, which are TIFF files at heart.
fn read_container(bytes: &[u8]) -> Option<Vec<Field>> {
    let exif = exif::Reader::new()
        .continue_on_error(true)
        .read_from_container(&mut Cursor::new(bytes))
        .or_else(|e| e.distill_partial_result(|_| ()))
        .ok()?;
    Some(exif.fields().cloned().collect())
}

/// Leaves out the thumbnail and everything that isn't true of an edited copy.
fn keep_true_details(mut fields: Vec<Field>) -> Vec<Field> {
    let mut seen = HashSet::new();
    fields.retain(|f| {
        let wanted = match f.tag.context() {
            Context::Tiff => MAIN_TAGS.contains(&f.tag),
            Context::Exif => !DROPPED_EXIF_TAGS.contains(&f.tag),
            Context::Gps => true,
            // Only says which color space the original has.
            _ => false,
        };
        let writable = !matches!(f.value, Value::Unknown(..)) && byte_len(&f.value) > 0;
        f.ifd_num == In::PRIMARY && wanted && writable && seen.insert(f.tag)
    });
    // Should it be too much, the longest values go first.
    fields.sort_by_key(|f| byte_len(&f.value));
    let mut total = 0;
    fields.retain(|f| {
        total += 12 + byte_len(&f.value);
        total <= MAX_BYTES
    });
    fields
}

fn byte_len(value: &Value) -> usize {
    match value {
        Value::Byte(v) => v.len(),
        Value::Ascii(v) => v.iter().map(|s| s.len() + 1).sum(),
        Value::Short(v) => v.len() * 2,
        Value::Long(v) => v.len() * 4,
        Value::Rational(v) => v.len() * 8,
        Value::SByte(v) => v.len(),
        Value::Undefined(v, _) => v.len(),
        Value::SShort(v) => v.len() * 2,
        Value::SLong(v) => v.len() * 4,
        Value::SRational(v) => v.len() * 8,
        Value::Float(v) => v.len() * 4,
        Value::Double(v) => v.len() * 8,
        Value::Unknown(..) => 0,
    }
}

/// Camera RAW through `rawler`, which knows where each maker keeps the details and can name more
/// lenses.
fn read_raw(bytes: &[u8]) -> Option<Vec<Field>> {
    // A parser bug on a malformed file must not take a worker thread down with it.
    let read = || {
        let source = RawSource::new_from_slice(bytes);
        let decoder = rawler::get_decoder(&source).ok()?;
        let params = RawDecodeParams::default();
        decoder.raw_metadata(&source, &params).ok()
    };
    std::panic::catch_unwind(read).ok()?.map(raw_fields)
}

type RawRational = rawler::formats::tiff::Rational;
type RawSRational = rawler::formats::tiff::SRational;

fn raw_fields(raw: RawMetadata) -> Vec<Field> {
    let string = |v: Option<String>| v.filter(|s| !s.is_empty()).map(|s| text(&s));
    let short = |v: Option<u16>| v.map(|v| Value::Short(vec![v]));
    let long = |v: Option<u32>| v.map(|v| Value::Long(vec![v]));
    let ratio = |v: &RawRational| Rational {
        num: v.n,
        denom: v.d,
    };
    let ratios = |v: &[RawRational]| Value::Rational(v.iter().map(ratio).collect());
    let rational = |v: Option<RawRational>| v.map(|v| ratios(&[v]));
    let triple = |v: Option<[RawRational; 3]>| v.map(|v| ratios(&v));
    let signed = |v: Option<RawSRational>| {
        v.map(|v| {
            Value::SRational(vec![SRational {
                num: v.n,
                denom: v.d,
            }])
        })
    };
    let byte = |v: Option<u8>| v.map(|v| Value::Byte(vec![v]));
    let undefined = |v: Option<Vec<u8>>| v.map(|v| Value::Undefined(v, 0));

    let e = raw.exif;
    let mut fields = vec![
        (Tag::Make, string(Some(raw.make))),
        (Tag::Model, string(Some(raw.model))),
        (Tag::Artist, string(e.artist)),
        (Tag::Copyright, string(e.copyright)),
        (Tag::ExposureTime, rational(e.exposure_time)),
        (Tag::FNumber, rational(e.fnumber)),
        (Tag::ExposureProgram, short(e.exposure_program)),
        (Tag::PhotographicSensitivity, short(e.iso_speed_ratings)),
        (Tag::SensitivityType, short(e.sensitivity_type)),
        (
            Tag::RecommendedExposureIndex,
            long(e.recommended_exposure_index),
        ),
        (Tag::ISOSpeed, long(e.iso_speed)),
        (Tag::DateTimeOriginal, string(e.date_time_original)),
        (Tag::DateTimeDigitized, string(e.create_date)),
        (Tag::OffsetTimeOriginal, string(e.offset_time_original)),
        (Tag::OffsetTimeDigitized, string(e.offset_time_digitized)),
        (Tag::SubSecTimeOriginal, string(e.sub_sec_time_original)),
        (Tag::SubSecTimeDigitized, string(e.sub_sec_time_digitized)),
        (Tag::ShutterSpeedValue, signed(e.shutter_speed_value)),
        (Tag::ApertureValue, rational(e.aperture_value)),
        (Tag::BrightnessValue, signed(e.brightness_value)),
        (Tag::ExposureBiasValue, signed(e.exposure_bias)),
        (Tag::MaxApertureValue, rational(e.max_aperture_value)),
        (Tag::SubjectDistance, rational(e.subject_distance)),
        (Tag::MeteringMode, short(e.metering_mode)),
        (Tag::LightSource, short(e.light_source)),
        (Tag::Flash, short(e.flash)),
        (Tag::FocalLength, rational(e.focal_length)),
        (Tag::FlashEnergy, rational(e.flash_energy)),
        (Tag::ExposureMode, short(e.exposure_mode)),
        (Tag::WhiteBalance, short(e.white_balance)),
        (Tag::SceneCaptureType, short(e.scene_capture_type)),
        (Tag::SubjectDistanceRange, short(e.subject_distance_range)),
        (Tag::CameraOwnerName, string(e.owner_name)),
        (Tag::BodySerialNumber, string(e.serial_number)),
        (Tag::LensSpecification, e.lens_spec.map(|v| ratios(&v))),
        (Tag::LensMake, string(e.lens_make)),
        (Tag::LensModel, string(e.lens_model)),
        (Tag::LensSerialNumber, string(e.lens_serial_number)),
    ];
    if let Some(g) = e.gps {
        fields.extend([
            (
                Tag::GPSVersionID,
                g.gps_version_id.map(|v| Value::Byte(v.to_vec())),
            ),
            (Tag::GPSLatitudeRef, string(g.gps_latitude_ref)),
            (Tag::GPSLatitude, triple(g.gps_latitude)),
            (Tag::GPSLongitudeRef, string(g.gps_longitude_ref)),
            (Tag::GPSLongitude, triple(g.gps_longitude)),
            (Tag::GPSAltitudeRef, byte(g.gps_altitude_ref)),
            (Tag::GPSAltitude, rational(g.gps_altitude)),
            (Tag::GPSTimeStamp, triple(g.gps_timestamp)),
            (Tag::GPSSatellites, string(g.gps_satellites)),
            (Tag::GPSStatus, string(g.gps_status)),
            (Tag::GPSMeasureMode, string(g.gps_measure_mode)),
            (Tag::GPSDOP, rational(g.gps_dop)),
            (Tag::GPSSpeedRef, string(g.gps_speed_ref)),
            (Tag::GPSSpeed, rational(g.gps_speed)),
            (Tag::GPSTrackRef, string(g.gps_track_ref)),
            (Tag::GPSTrack, rational(g.gps_track)),
            (Tag::GPSImgDirectionRef, string(g.gps_img_direction_ref)),
            (Tag::GPSImgDirection, rational(g.gps_img_direction)),
            (Tag::GPSMapDatum, string(g.gps_map_datum)),
            (Tag::GPSDestLatitudeRef, string(g.gps_dest_latitude_ref)),
            (Tag::GPSDestLatitude, triple(g.gps_dest_latitude)),
            (Tag::GPSDestLongitudeRef, string(g.gps_dest_longitude_ref)),
            (Tag::GPSDestLongitude, triple(g.gps_dest_longitude)),
            (Tag::GPSDestBearingRef, string(g.gps_dest_bearing_ref)),
            (Tag::GPSDestBearing, rational(g.gps_dest_bearing)),
            (Tag::GPSDestDistanceRef, string(g.gps_dest_distance_ref)),
            (Tag::GPSDestDistance, rational(g.gps_dest_distance)),
            (Tag::GPSProcessingMethod, undefined(g.gps_processing_method)),
            (Tag::GPSAreaInformation, undefined(g.gps_area_information)),
            (Tag::GPSDateStamp, string(g.gps_date_stamp)),
            (Tag::GPSDifferential, short(g.gps_differential)),
            (
                Tag::GPSHPositioningError,
                rational(g.gps_h_positioning_error),
            ),
        ]);
    }
    fields
        .into_iter()
        .filter_map(|(tag, value)| Some(field(tag, value?)))
        .collect()
}

/// The time in UTC, as EXIF writes it: `2026:12:30 16:54:45`.
fn exif_date(time: SystemTime) -> String {
    let secs = time
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let (days, secs) = (secs / 86_400, secs % 86_400);
    // Counts days from 1 March of year 0, so that a leap day ends its year.
    // https://howardhinnant.github.io/date_algorithms.html#civil_from_days
    let days = days + 719_468;
    let era = days / 146_097;
    let day_of_era = days % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = (shifted_month + 2) % 12 + 1;
    let year = era * 400 + year_of_era + i64::from(month <= 2);
    let (hour, minute, second) = (secs / 3600, secs / 60 % 60, secs % 60);
    format!("{year:04}:{month:02}:{day:02} {hour:02}:{minute:02}:{second:02}")
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use shady_core::Image;

    use super::*;
    use crate::imaging::{self, Format};

    const FORMATS: [Format; 4] = [Format::Jpeg, Format::Png, Format::Webp, Format::Tiff];

    fn image() -> Image {
        Image::new(12, 8, (0..96).map(|i| [i as f32 / 96.0; 3]).collect())
    }

    fn now() -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(1_798_649_685)
    }

    fn degrees(d: u32, m: u32, s: u32) -> Value {
        let whole = |num| Rational { num, denom: 1 };
        Value::Rational(vec![whole(d), whole(m), whole(s)])
    }

    /// What a camera writes, with some of everything that must not end up in an export.
    fn camera_fields() -> Vec<Field> {
        let thumbnail = Field {
            tag: Tag::ImageDescription,
            ifd_num: In::THUMBNAIL,
            value: text("thumbnail"),
        };
        vec![
            field(Tag::Make, text("Canon")),
            field(Tag::Model, text("Canon EOS R6")),
            field(Tag::Orientation, Value::Short(vec![6])),
            field(Tag::Software, text("Firmware 1.0")),
            field(Tag::DateTime, text("2026:07:01 10:00:00")),
            field(Tag::WhitePoint, degrees(1, 2, 3)),
            field(Tag::DateTimeOriginal, text("2026:07:01 09:30:00")),
            field(Tag::OffsetTime, text("+02:00")),
            field(Tag::LensModel, text("RF35mm F1.8")),
            field(Tag::PhotographicSensitivity, Value::Short(vec![400])),
            field(Tag::MakerNote, Value::Undefined(b"secret".to_vec(), 0)),
            field(Tag::ColorSpace, Value::Short(vec![0xffff])),
            field(Tag::PixelXDimension, Value::Short(vec![6000])),
            field(Tag::GPSLatitudeRef, text("N")),
            field(Tag::GPSLatitude, degrees(47, 22, 10)),
            field(Tag::InteroperabilityIndex, text("R03")),
            thumbnail,
        ]
    }

    fn photo(format: Format, fields: &[Field]) -> Vec<u8> {
        imaging::encode_with_exif(&image(), format, 90, fields).unwrap()
    }

    /// Exports `original` and returns the fields of the new file, unfiltered.
    fn export(original: &[u8], format: Format, remove_location: bool) -> Vec<Field> {
        let metadata = Metadata::read(original).unwrap_or_default();
        let fields = metadata.for_export(12, 8, now(), remove_location);
        read_container(&photo(format, &fields)).unwrap()
    }

    fn shown(fields: &[Field], tag: Tag) -> Option<String> {
        let mut found = fields.iter().filter(|f| f.tag == tag);
        let value = found.next().map(|f| f.display_value().to_string());
        assert!(found.next().is_none(), "{tag} is there twice");
        value
    }

    #[test]
    fn every_format_keeps_the_photo_details_and_corrects_the_rest() {
        for (from, to) in FORMATS
            .into_iter()
            .flat_map(|from| FORMATS.map(|to| (from, to)))
        {
            let fields = export(&photo(from, &camera_fields()), to, false);
            let version = env!("CARGO_PKG_VERSION");
            for (tag, expected) in [
                (Tag::Make, "\"Canon\""),
                (Tag::LensModel, "\"RF35mm F1.8\""),
                (Tag::PhotographicSensitivity, "400"),
                (Tag::DateTimeOriginal, "2026-07-01 09:30:00"),
                (Tag::GPSLatitude, "47 deg 22 min 10 sec"),
                (Tag::Orientation, "row 0 at top and column 0 at left"),
                (Tag::Software, &format!("\"Shady 16 {version}\"")),
                (Tag::DateTime, "2026-12-30 16:54:45"),
                (Tag::OffsetTime, "\"+00:00\""),
                (Tag::ColorSpace, "sRGB"),
                (Tag::PixelXDimension, "12"),
                (Tag::PixelYDimension, "8"),
            ] {
                let actual = shown(&fields, tag);
                assert_eq!(
                    actual.as_deref(),
                    Some(expected),
                    "{tag}, {from:?} to {to:?}"
                );
            }
            for tag in [Tag::MakerNote, Tag::WhitePoint, Tag::InteroperabilityIndex] {
                assert_eq!(shown(&fields, tag), None, "{tag}, {from:?} to {to:?}");
            }
            assert!(fields.iter().all(|f| f.ifd_num == In::PRIMARY));
        }
    }

    #[test]
    fn the_location_can_be_removed() {
        for format in FORMATS {
            let fields = export(&photo(Format::Jpeg, &camera_fields()), format, true);
            assert!(fields.iter().all(|f| f.tag.context() != Context::Gps));
            assert!(shown(&fields, Tag::GPSInfoIFDPointer).is_none());
            assert!(shown(&fields, Tag::LensModel).is_some());
        }
    }

    #[test]
    fn a_photo_without_metadata_gets_only_what_is_true_of_the_export() {
        let original = photo(Format::Png, &[]);
        assert!(Metadata::read(&original).is_none());
        let fields = export(&original, Format::Jpeg, false);
        assert_eq!(fields.len(), 8, "{fields:?}");
        assert_eq!(shown(&fields, Tag::ColorSpace).unwrap(), "sRGB");
    }

    #[test]
    fn too_much_metadata_loses_its_longest_values() {
        let mut fields = camera_fields();
        let long = Value::Undefined(vec![1; 70_000], 0);
        fields.push(field(Tag::UserComment, long));
        let fields = export(&photo(Format::Png, &fields), Format::Jpeg, false);
        assert_eq!(shown(&fields, Tag::UserComment), None);
        assert!(shown(&fields, Tag::LensModel).is_some());
    }

    #[test]
    fn an_exported_tiff_is_not_mistaken_for_raw() {
        let makes = [
            "Canon",
            "NIKON CORPORATION",
            "SONY",
            "FUJIFILM",
            "OLYMPUS",
            "Panasonic",
            "PENTAX",
            "Leica Camera AG",
            "Hasselblad",
        ];
        for make in makes {
            let tiff = photo(Format::Tiff, &[field(Tag::Make, text(make))]);
            let back = imaging::decode(&tiff, 1).unwrap().into_image();
            assert_eq!(back.to_srgb8(), image().to_srgb8(), "{make}");
            let make_kept = shown(&export(&tiff, Format::Jpeg, false), Tag::Make);
            assert_eq!(make_kept, Some(format!("\"{make}\"")));
        }
    }

    #[test]
    fn raw_files_keep_the_photo_details_only() {
        let dng = |number, value| field(Tag(Context::Tiff, number), value);
        let mut fields = camera_fields();
        fields.retain(|f| f.ifd_num == In::PRIMARY);
        fields.extend([
            field(Tag::ImageWidth, Value::Long(vec![64])),
            field(Tag::ImageLength, Value::Long(vec![48])),
            field(Tag::BitsPerSample, Value::Short(vec![16])),
            field(Tag::Compression, Value::Short(vec![1])),
            field(Tag::PhotometricInterpretation, Value::Short(vec![32803])),
            field(Tag::SamplesPerPixel, Value::Short(vec![1])),
            field(Tag::RowsPerStrip, Value::Long(vec![48])),
            dng(33421, Value::Short(vec![2, 2])),
            dng(33422, Value::Byte(vec![0, 1, 1, 2])),
            dng(50706, Value::Byte(vec![1, 4, 0, 0])),
            dng(50708, text("Canon EOS R6")),
            dng(50778, Value::Short(vec![21])),
        ]);
        let sensor = vec![0; 64 * 48 * 2];
        let strips = [&sensor[..]];
        let mut writer = Writer::new();
        fields.iter().for_each(|f| writer.push_field(f));
        writer.set_strips(&strips, In::PRIMARY);
        let mut raw = Cursor::new(Vec::new());
        writer.write(&mut raw, true).unwrap();
        let raw = raw.into_inner();

        assert!(read_raw(&raw).is_some());
        let fields = export(&raw, Format::Jpeg, false);
        for (tag, expected) in [
            (Tag::Make, "\"Canon\""),
            (Tag::LensModel, "\"RF35mm F1.8\""),
            (Tag::DateTimeOriginal, "2026-07-01 09:30:00"),
            (Tag::GPSLatitude, "47 deg 22 min 10 sec"),
            (Tag::PixelXDimension, "12"),
        ] {
            assert_eq!(shown(&fields, tag).as_deref(), Some(expected), "{tag}");
        }
        assert!(fields.iter().all(|f| f.tag.number() < 50_000));
        assert_eq!(shown(&fields, Tag::ImageWidth), None);
    }

    #[test]
    fn unreadable_metadata_is_ignored() {
        for bytes in [&b"II*\0\x08\0\0\0"[..], b"MM\0*\xff\xff\xff\xff", b"", b"x"] {
            assert!(Metadata::read(bytes).is_none());
        }
    }

    #[test]
    fn dates_are_written_the_exif_way() {
        for (secs, expected) in [
            (0, "1970:01:01 00:00:00"),
            (951_782_400, "2000:02:29 00:00:00"),
            (1_798_649_685, "2026:12:30 16:54:45"),
            (1_798_761_599, "2026:12:31 23:59:59"),
            (4_107_542_400, "2100:03:01 00:00:00"),
        ] {
            assert_eq!(exif_date(UNIX_EPOCH + Duration::from_secs(secs)), expected);
        }
    }
}
