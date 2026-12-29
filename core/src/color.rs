//! Colour adjustments: white balance (temperature and tint), vibrance and saturation.

use crate::image::{luminance, Image};
use crate::parallel::for_each_band;
use crate::recipe::Color;

pub(crate) fn apply(img: &mut Image, color: &Color, threads: usize) {
    let gains = white_balance_gains(color.temperature, color.tint);
    let saturation = 1.0 + color.saturation / 100.0;
    let vibrance = color.vibrance / 100.0;
    let adjust_saturation = saturation != 1.0 || vibrance != 0.0;

    let width = img.width() as usize;
    for_each_band(img.pixels_mut(), width, threads, |_, band| {
        for p in band {
            let mut q = [p[0] * gains[0], p[1] * gains[1], p[2] * gains[2]];
            if adjust_saturation {
                let lum = luminance(q);
                let max = q[0].max(q[1]).max(q[2]);
                let min = q[0].min(q[1]).min(q[2]);
                // Current saturation in 0..=1; vibrance acts mostly on muted colours.
                let current = if max > 1e-6 { (max - min) / max } else { 0.0 };
                let factor = (saturation * (1.0 + vibrance * (1.0 - current))).max(0.0);
                q = q.map(|c| (lum + (c - lum) * factor).max(0.0));
            }
            *p = q;
        }
    });
}

/// Per-channel gains for relative white balance, normalized so neutral grey keeps its luminance.
fn white_balance_gains(temperature: f32, tint: f32) -> [f32; 3] {
    let t = temperature / 100.0;
    let g = tint / 100.0;
    let raw = [1.0 + 0.25 * t, 1.0 - 0.2 * g, 1.0 - 0.25 * t];
    let norm = luminance(raw);
    raw.map(|c| c / norm)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply_to(p: [f32; 3], color: &Color) -> [f32; 3] {
        let mut img = Image::filled(1, 1, p);
        apply(&mut img, color, 1);
        img.pixels()[0]
    }

    #[test]
    fn identity_leaves_pixels_untouched() {
        let p = [0.3, 0.2, 0.1];
        assert_eq!(apply_to(p, &Color::default()), p);
    }

    #[test]
    fn warmer_temperature_raises_red_and_lowers_blue() {
        let warm = Color {
            temperature: 50.0,
            ..Color::default()
        };
        let p = apply_to([0.5; 3], &warm);
        assert!(p[0] > 0.5 && p[2] < 0.5);
        assert!(
            (luminance(p) - 0.5).abs() < 1e-5,
            "grey luminance must be kept"
        );
    }

    #[test]
    fn positive_tint_is_magenta() {
        let p = apply_to(
            [0.5; 3],
            &Color {
                tint: 60.0,
                ..Color::default()
            },
        );
        assert!(p[1] < p[0] && p[1] < p[2]);
    }

    #[test]
    fn minus_100_saturation_is_greyscale() {
        let p = apply_to(
            [0.6, 0.3, 0.1],
            &Color {
                saturation: -100.0,
                ..Color::default()
            },
        );
        assert!((p[0] - p[1]).abs() < 1e-6 && (p[1] - p[2]).abs() < 1e-6);
    }

    #[test]
    fn vibrance_boosts_muted_colours_more_than_vivid_ones() {
        let vib = Color {
            vibrance: 100.0,
            ..Color::default()
        };
        let spread = |p: [f32; 3]| p[0] - p[2];
        let muted = [0.5, 0.45, 0.4];
        let vivid = [0.8, 0.1, 0.05];
        let muted_gain = spread(apply_to(muted, &vib)) / spread(muted);
        let vivid_gain = spread(apply_to(vivid, &vib)) / spread(vivid);
        assert!(muted_gain > vivid_gain);
    }

    #[test]
    fn never_produces_negative_light() {
        let p = apply_to(
            [0.9, 0.01, 0.0],
            &Color {
                saturation: 100.0,
                vibrance: 100.0,
                ..Color::default()
            },
        );
        assert!(p.iter().all(|&c| c >= 0.0));
    }
}
