//! Orientation, straightening and cropping.

use crate::image::Image;
use crate::recipe::{Crop, Geometry};

pub(crate) fn apply(img: Image, geometry: &Geometry, threads: usize) -> Image {
    let mut img = orient(
        img,
        geometry.quarter_turns,
        geometry.flip_horizontal,
        geometry.flip_vertical,
        threads,
    );
    if geometry.straighten != 0.0 {
        img = straighten(&img, geometry.straighten, threads);
    }
    if let Some(crop) = geometry.crop {
        img = crop_image(&img, crop, threads);
    }
    img
}

/// Exact quarter-turn rotation (clockwise) and mirroring. No resampling.
pub(crate) fn orient(
    img: Image,
    quarter_turns: u8,
    flip_h: bool,
    flip_v: bool,
    threads: usize,
) -> Image {
    let turns = quarter_turns % 4;
    if turns == 0 && !flip_h && !flip_v {
        return img;
    }
    let (w, h) = (img.width(), img.height());
    let (ow, oh) = if turns % 2 == 1 { (h, w) } else { (w, h) };
    Image::from_rows(ow, oh, threads, |oy, row| {
        for (ox, out) in (0..ow).zip(row) {
            // Undo the flips (applied after rotation), then undo the rotation.
            let fx = if flip_h { ow - 1 - ox } else { ox };
            let fy = if flip_v { oh - 1 - oy } else { oy };
            let (sx, sy) = match turns {
                0 => (fx, fy),
                1 => (fy, h - 1 - fx),
                2 => (w - 1 - fx, h - 1 - fy),
                _ => (w - 1 - fy, fx),
            };
            *out = img.get(sx, sy);
        }
    })
}

/// Scale of the largest same-aspect rectangle that fits inside the image rotated by `degrees`.
pub(crate) fn straighten_scale(width: u32, height: u32, degrees: f32) -> f32 {
    let (w, h) = (width as f32, height as f32);
    let a = degrees.abs().to_radians();
    let (sin, cos) = a.sin_cos();
    (w / (w * cos + h * sin)).min(h / (w * sin + h * cos))
}

/// Rotates by `degrees` (clockwise) around the centre with bilinear sampling, and crops to the
/// largest rectangle with the original aspect ratio, so the result has no empty corners.
fn straighten(img: &Image, degrees: f32, threads: usize) -> Image {
    let (w, h) = (img.width(), img.height());
    let scale = straighten_scale(w, h, degrees);
    let ow = ((w as f32 * scale).round() as u32).max(1);
    let oh = ((h as f32 * scale).round() as u32).max(1);
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    let (ocx, ocy) = (ow as f32 / 2.0, oh as f32 / 2.0);

    Image::from_rows(ow, oh, threads, |oy, row| {
        for (ox, out) in (0..ow).zip(row) {
            let dx = ox as f32 + 0.5 - ocx;
            let dy = oy as f32 + 0.5 - ocy;
            // Inverse rotation: output (clockwise-rotated) back to source coordinates.
            let sx = cos * dx + sin * dy + cx;
            let sy = -sin * dx + cos * dy + cy;
            *out = sample_bilinear(img, sx, sy);
        }
    })
}

/// Bilinear sample at continuous pixel coordinates (pixel centres at `i + 0.5`), edges clamped.
fn sample_bilinear(img: &Image, x: f32, y: f32) -> [f32; 3] {
    let max_x = img.width() as f32 - 1.0;
    let max_y = img.height() as f32 - 1.0;
    let fx = (x - 0.5).clamp(0.0, max_x);
    let fy = (y - 0.5).clamp(0.0, max_y);
    let (x0, y0) = (fx.floor(), fy.floor());
    let (tx, ty) = (fx - x0, fy - y0);
    let (x0, y0) = (x0 as u32, y0 as u32);
    let x1 = (x0 + 1).min(img.width() - 1);
    let y1 = (y0 + 1).min(img.height() - 1);
    let (a, b, c, d) = (
        img.get(x0, y0),
        img.get(x1, y0),
        img.get(x0, y1),
        img.get(x1, y1),
    );
    std::array::from_fn(|i| {
        let top = a[i] + (b[i] - a[i]) * tx;
        let bottom = c[i] + (d[i] - c[i]) * tx;
        top + (bottom - top) * ty
    })
}

/// Pixel rectangle `(x, y, width, height)` of a normalized crop, at least 1x1 and inside the image.
pub(crate) fn crop_rect(width: u32, height: u32, crop: Crop) -> (u32, u32, u32, u32) {
    let x = ((crop.x * width as f32).round() as u32).min(width - 1);
    let y = ((crop.y * height as f32).round() as u32).min(height - 1);
    let cw = ((crop.width * width as f32).round() as u32).clamp(1, width - x);
    let ch = ((crop.height * height as f32).round() as u32).clamp(1, height - y);
    (x, y, cw, ch)
}

fn crop_image(img: &Image, crop: Crop, threads: usize) -> Image {
    let (x, y, cw, ch) = crop_rect(img.width(), img.height(), crop);
    let (w, x) = (img.width() as usize, x as usize);
    Image::from_rows(cw, ch, threads, |oy, row| {
        let start = (y + oy) as usize * w + x;
        row.copy_from_slice(&img.pixels()[start..start + row.len()]);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 3x2 image whose red channel encodes the pixel index.
    fn numbered() -> Image {
        Image::new(3, 2, (0..6).map(|i| [i as f32, 0.0, 0.0]).collect())
    }

    fn reds(img: &Image) -> Vec<f32> {
        img.pixels().iter().map(|p| p[0]).collect()
    }

    // Source layout:
    // 0 1 2
    // 3 4 5

    #[test]
    fn quarter_turn_clockwise() {
        let out = orient(numbered(), 1, false, false, 1);
        assert_eq!((out.width(), out.height()), (2, 3));
        assert_eq!(reds(&out), vec![3.0, 0.0, 4.0, 1.0, 5.0, 2.0]);
    }

    #[test]
    fn half_turn() {
        let out = orient(numbered(), 2, false, false, 1);
        assert_eq!(reds(&out), vec![5.0, 4.0, 3.0, 2.0, 1.0, 0.0]);
    }

    #[test]
    fn three_quarter_turns() {
        let out = orient(numbered(), 3, false, false, 1);
        assert_eq!(reds(&out), vec![2.0, 5.0, 1.0, 4.0, 0.0, 3.0]);
    }

    #[test]
    fn four_turns_and_double_flips_are_identity() {
        let once = orient(numbered(), 1, false, false, 1);
        let back = orient(
            orient(orient(once, 1, false, false, 1), 1, false, false, 1),
            1,
            false,
            false,
            1,
        );
        assert_eq!(back, numbered());
        assert_eq!(
            orient(numbered(), 0, true, true, 1),
            orient(numbered(), 2, false, false, 1)
        );
    }

    #[test]
    fn horizontal_flip() {
        let out = orient(numbered(), 0, true, false, 1);
        assert_eq!(reds(&out), vec![2.0, 1.0, 0.0, 5.0, 4.0, 3.0]);
    }

    #[test]
    fn flip_applies_after_rotation() {
        let out = orient(numbered(), 1, true, false, 1);
        assert_eq!(reds(&out), vec![0.0, 3.0, 1.0, 4.0, 2.0, 5.0]);
    }

    #[test]
    fn crop_selects_the_right_pixels() {
        let crop = Crop {
            x: 1.0 / 3.0,
            y: 0.5,
            width: 2.0 / 3.0,
            height: 0.5,
        };
        let out = crop_image(&numbered(), crop, 1);
        assert_eq!(reds(&out), vec![4.0, 5.0]);
    }

    #[test]
    fn straighten_scale_is_one_at_zero_and_shrinks_with_angle() {
        assert!((straighten_scale(400, 300, 0.0) - 1.0).abs() < 1e-6);
        let s5 = straighten_scale(400, 300, 5.0);
        let s20 = straighten_scale(400, 300, -20.0);
        assert!(s5 < 1.0 && s20 < s5);
    }

    #[test]
    fn straightening_a_flat_image_keeps_it_flat_and_keeps_aspect() {
        let img = Image::filled(40, 30, [0.5; 3]);
        let out = straighten(&img, 10.0, 1);
        assert!(out.pixels().iter().all(|p| (p[0] - 0.5).abs() < 1e-6));
        let aspect = out.width() as f32 / out.height() as f32;
        assert!((aspect - 4.0 / 3.0).abs() < 0.06);
    }
}
