//! The edit recipe: every adjustment the user made, as plain numbers.
//!
//! A default recipe is the identity edit. Slider values use the ranges documented on each field;
//! [`Recipe::sanitized`] clamps anything out of range (and replaces NaN with the default), so the
//! pipeline never has to trust its input.

/// All edits applied to one photo.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Recipe {
    pub light: Light,
    pub color: Color,
    pub detail: Detail,
    pub geometry: Geometry,
}

/// Tone adjustments.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Light {
    /// Exposure in stops (EV), `-5.0..=5.0`.
    pub exposure: f32,
    /// `-100.0..=100.0`.
    pub contrast: f32,
    /// Darkens (negative) or brightens (positive) the bright tones, `-100.0..=100.0`.
    pub highlights: f32,
    /// Darkens (negative) or brightens (positive) the dark tones, `-100.0..=100.0`.
    pub shadows: f32,
    /// Moves the white point, `-100.0..=100.0`.
    pub whites: f32,
    /// Moves the black point, `-100.0..=100.0`.
    pub blacks: f32,
}

/// Colour adjustments.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Color {
    /// Relative white balance: negative is cooler (blue), positive warmer (yellow), `-100.0..=100.0`.
    pub temperature: f32,
    /// Negative is greener, positive more magenta, `-100.0..=100.0`.
    pub tint: f32,
    /// Saturation boost weighted toward muted colours, `-100.0..=100.0`.
    pub vibrance: f32,
    /// Uniform saturation; `-100.0` is greyscale, `-100.0..=100.0`.
    pub saturation: f32,
}

/// Detail adjustments.
#[derive(Clone, Debug, PartialEq)]
pub struct Detail {
    /// Sharpening amount, `0.0..=100.0`.
    pub sharpness: f32,
    /// Sharpening radius in pixels of the full-size image, `0.5..=3.0`.
    pub sharpen_radius: f32,
}

impl Default for Detail {
    fn default() -> Self {
        Self {
            sharpness: 0.0,
            sharpen_radius: 1.0,
        }
    }
}

/// Orientation, straightening and crop. Applied in that order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Geometry {
    /// Clockwise quarter turns, `0..=3`.
    pub quarter_turns: u8,
    /// Mirror left-right (after rotating).
    pub flip_horizontal: bool,
    /// Mirror top-bottom (after rotating).
    pub flip_vertical: bool,
    /// Fine rotation in degrees, clockwise positive, `-45.0..=45.0`. The result is cropped to the
    /// largest rectangle of the same aspect ratio, so no empty corners appear.
    pub straighten: f32,
    /// Crop in the oriented and straightened frame. `None` keeps the whole image.
    pub crop: Option<Crop>,
}

/// A crop rectangle in normalized coordinates (`0.0..=1.0` of width and height).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crop {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Crop {
    /// Smallest allowed crop side, as a fraction of the image.
    pub const MIN_SIDE: f32 = 0.01;

    pub const FULL: Crop = Crop {
        x: 0.0,
        y: 0.0,
        width: 1.0,
        height: 1.0,
    };

    fn sanitized(self) -> Self {
        let x = finite_or(self.x, 0.0).clamp(0.0, 1.0 - Self::MIN_SIDE);
        let y = finite_or(self.y, 0.0).clamp(0.0, 1.0 - Self::MIN_SIDE);
        // `.max` guards against `1.0 - x` rounding just below MIN_SIDE.
        let width = finite_or(self.width, 1.0).clamp(Self::MIN_SIDE, (1.0 - x).max(Self::MIN_SIDE));
        let height =
            finite_or(self.height, 1.0).clamp(Self::MIN_SIDE, (1.0 - y).max(Self::MIN_SIDE));
        Self {
            x,
            y,
            width,
            height,
        }
    }

    fn is_full(&self) -> bool {
        self.x <= 0.0 && self.y <= 0.0 && self.width >= 1.0 && self.height >= 1.0
    }
}

impl Recipe {
    /// Returns a copy with every value clamped to its documented range and NaN replaced by the
    /// default. A full-frame crop becomes `None`.
    pub fn sanitized(&self) -> Self {
        let l = &self.light;
        let c = &self.color;
        let d = &self.detail;
        let g = &self.geometry;
        Self {
            light: Light {
                exposure: slider(l.exposure, 5.0),
                contrast: slider(l.contrast, 100.0),
                highlights: slider(l.highlights, 100.0),
                shadows: slider(l.shadows, 100.0),
                whites: slider(l.whites, 100.0),
                blacks: slider(l.blacks, 100.0),
            },
            color: Color {
                temperature: slider(c.temperature, 100.0),
                tint: slider(c.tint, 100.0),
                vibrance: slider(c.vibrance, 100.0),
                saturation: slider(c.saturation, 100.0),
            },
            detail: Detail {
                sharpness: finite_or(d.sharpness, 0.0).clamp(0.0, 100.0),
                sharpen_radius: finite_or(d.sharpen_radius, 1.0).clamp(0.5, 3.0),
            },
            geometry: Geometry {
                quarter_turns: g.quarter_turns % 4,
                flip_horizontal: g.flip_horizontal,
                flip_vertical: g.flip_vertical,
                straighten: slider(g.straighten, 45.0),
                crop: g.crop.map(Crop::sanitized).filter(|c| !c.is_full()),
            },
        }
    }

    /// Whether this recipe leaves the image unchanged.
    pub fn is_identity(&self) -> bool {
        *self == Recipe::default()
    }
}

fn finite_or(v: f32, default: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        default
    }
}

/// A symmetric slider centred on zero.
fn slider(v: f32, limit: f32) -> f32 {
    finite_or(v, 0.0).clamp(-limit, limit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_identity() {
        assert!(Recipe::default().is_identity());
        assert!(Recipe::default().sanitized().is_identity());
    }

    #[test]
    fn sanitizing_clamps_and_replaces_nan() {
        let mut r = Recipe::default();
        r.light.exposure = 99.0;
        r.light.contrast = f32::NAN;
        r.color.saturation = -500.0;
        r.detail.sharpen_radius = 0.0;
        r.geometry.quarter_turns = 7;
        let s = r.sanitized();
        assert_eq!(s.light.exposure, 5.0);
        assert_eq!(s.light.contrast, 0.0);
        assert_eq!(s.color.saturation, -100.0);
        assert_eq!(s.detail.sharpen_radius, 0.5);
        assert_eq!(s.geometry.quarter_turns, 3);
    }

    #[test]
    fn crop_is_kept_inside_the_frame() {
        let mut r = Recipe::default();
        r.geometry.crop = Some(Crop {
            x: 0.8,
            y: -0.2,
            width: 0.5,
            height: 2.0,
        });
        let c = r.sanitized().geometry.crop.unwrap();
        assert_eq!(c.x, 0.8);
        assert_eq!(c.y, 0.0);
        assert!((c.x + c.width - 1.0).abs() < 1e-6);
        assert_eq!(c.height, 1.0);
    }

    #[test]
    fn full_frame_crop_becomes_none() {
        let mut r = Recipe::default();
        r.geometry.crop = Some(Crop::FULL);
        assert_eq!(r.sanitized().geometry.crop, None);
    }
}
