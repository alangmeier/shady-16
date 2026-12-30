//! Downscaling for previews and thumbnails.

use crate::image::{assert_srgb8_len, decode_lut, Image};

/// Downscales so neither side exceeds `max_side`, averaging source pixels (area filter).
/// Images that already fit are returned unchanged; this never upscales.
///
/// `threads` works as in [`RenderOptions::threads`](crate::RenderOptions::threads).
pub fn resize_to_fit(img: &Image, max_side: u32, threads: usize) -> Image {
    let size = (img.width(), img.height());
    shrink(size, img.pixels(), max_side, threads, |p| p).unwrap_or_else(|| img.copy(threads))
}

/// Same as [`Image::from_srgb8`] followed by [`resize_to_fit`], to the last bit, without making
/// the full-size [`Image`]. That one takes four times the memory of `rgb`, and filling it takes
/// about as long as decoding a JPEG.
///
/// # Panics
/// If `rgb.len() != width * height * 3`.
pub fn srgb8_to_fit(width: u32, height: u32, rgb: &[u8], max_side: u32, threads: usize) -> Image {
    assert_srgb8_len(width, height, rgb);
    let lut = decode_lut();
    let to_linear = |p: [u8; 3]| p.map(|c| lut[c as usize]);
    let pixels = rgb.as_chunks::<3>().0;
    shrink((width, height), pixels, max_side, threads, to_linear)
        .unwrap_or_else(|| Image::from_srgb8(width, height, rgb))
}

/// The work behind [`resize_to_fit`], on any kind of pixel. `None` when the image already fits.
fn shrink<P: Copy + Sync>(
    (w, h): (u32, u32),
    pixels: &[P],
    max_side: u32,
    threads: usize,
    to_linear: impl Fn(P) -> [f32; 3] + Sync,
) -> Option<Image> {
    let max_side = max_side.max(1);
    if w <= max_side && h <= max_side {
        return None;
    }
    let scale = max_side as f64 / w.max(h) as f64;
    let ow = ((w as f64 * scale).round() as u32).clamp(1, max_side);
    let oh = ((h as f64 * scale).round() as u32).clamp(1, max_side);

    // Each output pixel averages the source pixels whose centres fall in its footprint.
    let x_ranges = footprints(w, ow);
    let y_ranges = footprints(h, oh);
    let w = w as usize;
    Some(Image::from_rows(ow, oh, threads, |oy, row| {
        let (y0, y1) = y_ranges[oy as usize];
        let lines = &pixels[y0 as usize * w..y1 as usize * w];
        for (out, &(x0, x1)) in row.iter_mut().zip(&x_ranges) {
            let mut acc = [0.0f32; 3];
            // `max` because chunks of an image without pixels must not have length zero.
            for line in lines.chunks_exact(w.max(1)) {
                for &p in &line[x0 as usize..x1 as usize] {
                    let p = to_linear(p);
                    acc[0] += p[0];
                    acc[1] += p[1];
                    acc[2] += p[2];
                }
            }
            let n = ((x1 - x0) * (y1 - y0)) as f32;
            *out = acc.map(|c| c / n);
        }
    }))
}

/// Source index ranges for each of `dst` output cells across `src` input pixels. Never empty.
fn footprints(src: u32, dst: u32) -> Vec<(u32, u32)> {
    (0..dst)
        .map(|i| {
            let start = (i as u64 * src as u64 / dst as u64) as u32;
            let end = ((i as u64 + 1) * src as u64 / dst as u64) as u32;
            (start, end.max(start + 1).min(src))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_images_are_untouched() {
        let img = Image::filled(10, 5, [0.2; 3]);
        assert_eq!(resize_to_fit(&img, 10, 1), img);
    }

    #[test]
    fn keeps_aspect_ratio() {
        let out = resize_to_fit(&Image::filled(4000, 3000, [0.2; 3]), 1000, 1);
        assert_eq!((out.width(), out.height()), (1000, 750));
    }

    #[test]
    fn averages_pixels() {
        let img = Image::new(2, 1, vec![[0.0; 3], [1.0; 3]]);
        let out = resize_to_fit(&img, 1, 1);
        assert_eq!(out.pixels(), &[[0.5; 3]]);
    }

    #[test]
    fn shrinking_srgb8_directly_gives_the_same_bits() {
        let (w, h) = (331, 207);
        let rgb: Vec<u8> = (0..w * h * 3).map(|i| (i * 7919 % 251) as u8).collect();
        let bits = |img: &Image| -> Vec<_> {
            let values = img.pixels().iter().flatten();
            values.map(|v| v.to_bits()).collect()
        };
        for max_side in [1, 64, 330, 331, 1000] {
            for threads in [1, 4] {
                let direct = srgb8_to_fit(w, h, &rgb, max_side, threads);
                let two_steps = resize_to_fit(&Image::from_srgb8(w, h, &rgb), max_side, threads);
                assert_eq!(
                    (direct.width(), direct.height()),
                    (two_steps.width(), two_steps.height())
                );
                assert_eq!(bits(&direct), bits(&two_steps), "{max_side} px");
            }
        }
    }

    #[test]
    fn extreme_aspect_never_hits_zero() {
        let out = resize_to_fit(&Image::filled(5000, 2, [0.2; 3]), 100, 1);
        assert_eq!((out.width(), out.height()), (100, 1));
    }

    #[test]
    fn images_without_pixels_do_not_panic() {
        for (w, h) in [(0, 0), (0, 200), (200, 0)] {
            for threads in [1, 4] {
                let out = resize_to_fit(&Image::new(w, h, Vec::new()), 100, threads);
                assert!(out.width() <= 100 && out.height() <= 100);
            }
        }
    }
}
