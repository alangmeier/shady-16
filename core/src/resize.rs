//! Downscaling for previews and thumbnails.

use crate::image::Image;

/// Downscales so neither side exceeds `max_side`, averaging source pixels (area filter).
/// Images that already fit are returned unchanged; this never upscales.
///
/// `threads` works as in [`RenderOptions::threads`](crate::RenderOptions::threads).
pub fn resize_to_fit(img: &Image, max_side: u32, threads: usize) -> Image {
    let (w, h) = (img.width(), img.height());
    let max_side = max_side.max(1);
    if w <= max_side && h <= max_side {
        return img.copy(threads);
    }
    let scale = max_side as f64 / w.max(h) as f64;
    let ow = ((w as f64 * scale).round() as u32).clamp(1, max_side);
    let oh = ((h as f64 * scale).round() as u32).clamp(1, max_side);

    // Each output pixel averages the source pixels whose centres fall in its footprint.
    let x_ranges = footprints(w, ow);
    let y_ranges = footprints(h, oh);
    let (pixels, w) = (img.pixels(), w as usize);
    Image::from_rows(ow, oh, threads, |oy, row| {
        let (y0, y1) = y_ranges[oy as usize];
        let lines = &pixels[y0 as usize * w..y1 as usize * w];
        for (out, &(x0, x1)) in row.iter_mut().zip(&x_ranges) {
            let mut acc = [0.0f32; 3];
            // `max` because chunks of an image without pixels must not have length zero.
            for line in lines.chunks_exact(w.max(1)) {
                for p in &line[x0 as usize..x1 as usize] {
                    acc[0] += p[0];
                    acc[1] += p[1];
                    acc[2] += p[2];
                }
            }
            let n = ((x1 - x0) * (y1 - y0)) as f32;
            *out = acc.map(|c| c / n);
        }
    })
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
