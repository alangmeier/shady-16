//! Downscaling for previews and thumbnails.

use crate::image::Image;

/// Downscales so neither side exceeds `max_side`, averaging source pixels (area filter).
/// Images that already fit are returned unchanged; this never upscales.
pub fn resize_to_fit(img: &Image, max_side: u32) -> Image {
    let (w, h) = (img.width(), img.height());
    let max_side = max_side.max(1);
    if w <= max_side && h <= max_side {
        return img.clone();
    }
    let scale = max_side as f64 / w.max(h) as f64;
    let ow = ((w as f64 * scale).round() as u32).clamp(1, max_side);
    let oh = ((h as f64 * scale).round() as u32).clamp(1, max_side);

    // Each output pixel averages the source pixels whose centres fall in its footprint.
    let x_ranges = footprints(w, ow);
    let y_ranges = footprints(h, oh);
    let mut out = Vec::with_capacity(ow as usize * oh as usize);
    for &(y0, y1) in &y_ranges {
        for &(x0, x1) in &x_ranges {
            let mut acc = [0.0f32; 3];
            for y in y0..y1 {
                for x in x0..x1 {
                    let p = img.get(x, y);
                    acc[0] += p[0];
                    acc[1] += p[1];
                    acc[2] += p[2];
                }
            }
            let n = ((x1 - x0) * (y1 - y0)) as f32;
            out.push(acc.map(|c| c / n));
        }
    }
    Image::new(ow, oh, out)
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
        assert_eq!(resize_to_fit(&img, 10), img);
    }

    #[test]
    fn keeps_aspect_ratio() {
        let out = resize_to_fit(&Image::filled(4000, 3000, [0.2; 3]), 1000);
        assert_eq!((out.width(), out.height()), (1000, 750));
    }

    #[test]
    fn averages_pixels() {
        let img = Image::new(2, 1, vec![[0.0; 3], [1.0; 3]]);
        let out = resize_to_fit(&img, 1);
        assert_eq!(out.pixels(), &[[0.5; 3]]);
    }

    #[test]
    fn extreme_aspect_never_hits_zero() {
        let out = resize_to_fit(&Image::filled(5000, 2, [0.2; 3]), 100);
        assert_eq!((out.width(), out.height()), (100, 1));
    }
}
