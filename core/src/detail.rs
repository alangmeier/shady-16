//! Sharpening: an unsharp mask on perceptual luminance, so it adds no colour fringes.

use crate::image::{luminance, Image};

const GAMMA: f32 = 2.2;

/// Sharpens `img` in place. `amount` is the 0..=100 slider, `radius` the blur sigma in pixels.
pub(crate) fn sharpen(img: &mut Image, amount: f32, radius: f32) {
    if amount <= 0.0 || radius <= 0.0 {
        return;
    }
    let strength = amount / 100.0 * 1.5;
    let w = img.width() as usize;
    let h = img.height() as usize;

    let lum: Vec<f32> = img.pixels().iter().map(|&p| luminance(p)).collect();
    let lightness: Vec<f32> = lum.iter().map(|&l| l.max(0.0).powf(1.0 / GAMMA)).collect();
    let blurred = gaussian_blur(&lightness, w, h, radius);

    for (i, p) in img.pixels_mut().iter_mut().enumerate() {
        let l = lightness[i];
        let sharpened = (l + strength * (l - blurred[i])).max(0.0);
        let old = lum[i];
        if old > 1e-6 {
            let scale = sharpened.powf(GAMMA) / old;
            *p = p.map(|c| c * scale);
        }
    }
}

/// Separable Gaussian blur of a single channel, edges clamped.
fn gaussian_blur(src: &[f32], w: usize, h: usize, sigma: f32) -> Vec<f32> {
    let kernel = gaussian_kernel(sigma);
    let r = kernel.len() / 2;
    let mut tmp = vec![0.0; src.len()];
    let mut out = vec![0.0; src.len()];

    for y in 0..h {
        let row = &src[y * w..(y + 1) * w];
        for x in 0..w {
            let mut acc = 0.0;
            for (k, weight) in kernel.iter().enumerate() {
                let sx = (x + k).saturating_sub(r).min(w - 1);
                acc += row[sx] * weight;
            }
            tmp[y * w + x] = acc;
        }
    }
    for y in 0..h {
        for x in 0..w {
            let mut acc = 0.0;
            for (k, weight) in kernel.iter().enumerate() {
                let sy = (y + k).saturating_sub(r).min(h - 1);
                acc += tmp[sy * w + x] * weight;
            }
            out[y * w + x] = acc;
        }
    }
    out
}

fn gaussian_kernel(sigma: f32) -> Vec<f32> {
    let r = (sigma * 3.0).ceil().max(1.0) as i32;
    let weights: Vec<f32> = (-r..=r)
        .map(|i| (-(i * i) as f32 / (2.0 * sigma * sigma)).exp())
        .collect();
    let sum: f32 = weights.iter().sum();
    weights.into_iter().map(|v| v / sum).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kernel_sums_to_one() {
        for sigma in [0.5, 1.0, 2.5] {
            let sum: f32 = gaussian_kernel(sigma).iter().sum();
            assert!((sum - 1.0).abs() < 1e-5);
        }
    }

    #[test]
    fn flat_image_is_unchanged() {
        let mut img = Image::filled(8, 8, [0.3, 0.2, 0.1]);
        let before = img.clone();
        sharpen(&mut img, 100.0, 1.5);
        for (a, b) in img.pixels().iter().zip(before.pixels()) {
            for c in 0..3 {
                assert!((a[c] - b[c]).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn edges_gain_contrast() {
        // Left half dark, right half bright.
        let pixels = (0..16 * 4)
            .map(|i| if i % 16 < 8 { [0.1; 3] } else { [0.6; 3] })
            .collect();
        let mut img = Image::new(16, 4, pixels);
        sharpen(&mut img, 100.0, 1.0);
        assert!(img.get(7, 2)[0] < 0.1, "dark side of the edge gets darker");
        assert!(
            img.get(8, 2)[0] > 0.6,
            "bright side of the edge gets brighter"
        );
        assert!(
            (img.get(0, 2)[0] - 0.1).abs() < 1e-4,
            "far from the edge stays put"
        );
    }

    #[test]
    fn zero_amount_is_a_no_op() {
        let mut img = Image::new(2, 1, vec![[0.1; 3], [0.9; 3]]);
        let before = img.clone();
        sharpen(&mut img, 0.0, 1.0);
        assert_eq!(img, before);
    }
}
