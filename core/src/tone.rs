//! Light adjustments: exposure, black and white points, contrast, shadows and highlights.
//!
//! Exposure scales linear light. The other controls shape a tone curve applied to luminance in a
//! perceptual (gamma 2.2) space, and pixels are scaled by the luminance ratio, so hue and
//! saturation are preserved.

use crate::image::{luminance, Image};
use crate::parallel::for_each_band;
use crate::recipe::Light;

const GAMMA: f32 = 2.2;

pub(crate) fn apply(img: &mut Image, light: &Light, threads: usize) {
    let gain = 2f32.powf(light.exposure);
    let curve = ToneCurve::new(light);

    let width = img.width() as usize;
    for_each_band(img.pixels_mut(), width, threads, |_, band| {
        for p in band {
            let mut q = [p[0] * gain, p[1] * gain, p[2] * gain];
            if !curve.is_identity {
                let lum = luminance(q);
                let new_lum = curve.map_luminance(lum);
                if lum > 1e-6 {
                    let scale = new_lum / lum;
                    q = [q[0] * scale, q[1] * scale, q[2] * scale];
                } else {
                    // Pure black has no colour to preserve; a lifted black becomes neutral grey.
                    q = [new_lum; 3];
                }
            }
            *p = q;
        }
    });
}

struct ToneCurve {
    black: f32,
    white: f32,
    contrast: f32,
    shadows: f32,
    highlights: f32,
    is_identity: bool,
}

impl ToneCurve {
    fn new(light: &Light) -> Self {
        Self {
            black: -light.blacks / 100.0 * 0.1,
            white: 1.0 - light.whites / 100.0 * 0.2,
            contrast: light.contrast / 100.0 * 0.6,
            shadows: light.shadows / 100.0 * 0.12,
            highlights: light.highlights / 100.0 * 0.25,
            is_identity: light.contrast == 0.0
                && light.highlights == 0.0
                && light.shadows == 0.0
                && light.whites == 0.0
                && light.blacks == 0.0,
        }
    }

    fn map_luminance(&self, lum: f32) -> f32 {
        let l = lum.max(0.0).powf(1.0 / GAMMA);
        self.map_perceptual(l).max(0.0).powf(GAMMA)
    }

    /// The curve itself, on perceptual lightness where `0` is black and `1` is white.
    /// Every term keeps the curve monotonic at the slider extremes.
    fn map_perceptual(&self, l: f32) -> f32 {
        let mut l = (l - self.black) / (self.white - self.black);

        if (0.0..=1.0).contains(&l) {
            let s = l * l * (3.0 - 2.0 * l);
            l += self.contrast * (s - l);
        }

        // Each step is a monotonic function of the previous result, so the chain stays monotonic.
        // Shadows: a bump peaking at one third that leaves pure black and white alone.
        let m = l.clamp(0.0, 1.0);
        l += self.shadows * 6.75 * m * (1.0 - m) * (1.0 - m);
        // Highlights: strongest at white, so negative values pull back near-clipped tones.
        let m = l.clamp(0.0, 1.0);
        l += self.highlights * m * m;
        l
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grey(v: f32) -> Image {
        Image::filled(1, 1, [v; 3])
    }

    fn apply_to(v: f32, light: &Light) -> f32 {
        let mut img = grey(v);
        apply(&mut img, light, 1);
        img.pixels()[0][0]
    }

    #[test]
    fn identity_leaves_pixels_untouched() {
        let mut img = Image::new(2, 1, vec![[0.1, 0.5, 0.9], [0.0, 1.0, 0.25]]);
        let before = img.clone();
        apply(&mut img, &Light::default(), 1);
        assert_eq!(img, before);
    }

    #[test]
    fn one_stop_doubles_linear_light() {
        let light = Light {
            exposure: 1.0,
            ..Light::default()
        };
        assert!((apply_to(0.2, &light) - 0.4).abs() < 1e-6);
    }

    #[test]
    fn contrast_spreads_tones_apart() {
        let light = Light {
            contrast: 100.0,
            ..Light::default()
        };
        assert!(apply_to(0.05, &light) < 0.05);
        assert!(apply_to(0.6, &light) > 0.6);
    }

    #[test]
    fn shadows_lift_dark_tones_more_than_bright_ones() {
        let light = Light {
            shadows: 100.0,
            ..Light::default()
        };
        let dark_gain = apply_to(0.05, &light) / 0.05;
        let bright_gain = apply_to(0.8, &light) / 0.8;
        assert!(dark_gain > 1.2);
        assert!(bright_gain < 1.05);
    }

    #[test]
    fn negative_highlights_pull_back_bright_tones() {
        let light = Light {
            highlights: -100.0,
            ..Light::default()
        };
        assert!(apply_to(0.9, &light) < 0.8);
        assert!((apply_to(0.01, &light) - 0.01).abs() < 0.002);
    }

    #[test]
    fn colour_ratios_are_preserved() {
        let light = Light {
            contrast: 50.0,
            shadows: 40.0,
            ..Light::default()
        };
        let mut img = Image::filled(1, 1, [0.1, 0.2, 0.05]);
        apply(&mut img, &light, 1);
        let p = img.pixels()[0];
        assert!((p[1] / p[0] - 2.0).abs() < 1e-4);
        assert!((p[2] / p[0] - 0.5).abs() < 1e-4);
    }

    #[test]
    fn lifted_blacks_turn_pure_black_grey() {
        let light = Light {
            blacks: 100.0,
            ..Light::default()
        };
        let p = {
            let mut img = grey(0.0);
            apply(&mut img, &light, 1);
            img.pixels()[0]
        };
        assert!(p[0] > 0.0 && p[0] == p[1] && p[1] == p[2]);
    }

    #[test]
    fn curve_is_monotonic_at_every_slider_extreme() {
        for contrast in [-100.0, 0.0, 100.0] {
            for shadows in [-100.0, 100.0] {
                for highlights in [-100.0, 100.0] {
                    for (whites, blacks) in [(-100.0, -100.0), (100.0, 100.0)] {
                        let curve = ToneCurve::new(&Light {
                            exposure: 0.0,
                            contrast,
                            highlights,
                            shadows,
                            whites,
                            blacks,
                        });
                        let mut prev = f32::MIN;
                        for i in 0..=1000 {
                            let v = curve.map_perceptual(i as f32 / 1000.0 * 1.2 - 0.1);
                            assert!(
                                v >= prev - 1e-6,
                                "not monotonic: c={contrast} s={shadows} h={highlights} w={whites} b={blacks} at {i}"
                            );
                            prev = v;
                        }
                    }
                }
            }
        }
    }
}
