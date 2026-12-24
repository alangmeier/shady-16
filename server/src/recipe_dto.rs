//! JSON shape of an edit recipe. This is a stable file format (see docs/edit-format.md), kept
//! separate from `shady_core::Recipe` so the core can change without breaking saved edits.
//!
//! Every field is optional on input and defaults to "no change"; unknown fields are ignored so
//! files written by newer versions still load.

use serde::{Deserialize, Serialize};
use shady_core as sc;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RecipeDto {
    pub light: LightDto,
    pub color: ColorDto,
    pub detail: DetailDto,
    pub geometry: GeometryDto,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LightDto {
    pub exposure: f32,
    pub contrast: f32,
    pub highlights: f32,
    pub shadows: f32,
    pub whites: f32,
    pub blacks: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ColorDto {
    pub temperature: f32,
    pub tint: f32,
    pub vibrance: f32,
    pub saturation: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DetailDto {
    pub sharpness: f32,
    pub sharpen_radius: f32,
}

impl Default for DetailDto {
    fn default() -> Self {
        Self {
            sharpness: 0.0,
            sharpen_radius: 1.0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeometryDto {
    pub quarter_turns: u8,
    pub flip_horizontal: bool,
    pub flip_vertical: bool,
    pub straighten: f32,
    pub crop: Option<CropDto>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CropDto {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl From<&RecipeDto> for sc::Recipe {
    fn from(d: &RecipeDto) -> Self {
        let (l, c, de, g) = (&d.light, &d.color, &d.detail, &d.geometry);
        sc::Recipe {
            light: sc::Light {
                exposure: l.exposure,
                contrast: l.contrast,
                highlights: l.highlights,
                shadows: l.shadows,
                whites: l.whites,
                blacks: l.blacks,
            },
            color: sc::Color {
                temperature: c.temperature,
                tint: c.tint,
                vibrance: c.vibrance,
                saturation: c.saturation,
            },
            detail: sc::Detail {
                sharpness: de.sharpness,
                sharpen_radius: de.sharpen_radius,
            },
            geometry: sc::Geometry {
                quarter_turns: g.quarter_turns,
                flip_horizontal: g.flip_horizontal,
                flip_vertical: g.flip_vertical,
                straighten: g.straighten,
                crop: g.crop.map(|c| sc::Crop {
                    x: c.x,
                    y: c.y,
                    width: c.width,
                    height: c.height,
                }),
            },
        }
    }
}

impl From<&sc::Recipe> for RecipeDto {
    fn from(r: &sc::Recipe) -> Self {
        let (l, c, de, g) = (&r.light, &r.color, &r.detail, &r.geometry);
        RecipeDto {
            light: LightDto {
                exposure: l.exposure,
                contrast: l.contrast,
                highlights: l.highlights,
                shadows: l.shadows,
                whites: l.whites,
                blacks: l.blacks,
            },
            color: ColorDto {
                temperature: c.temperature,
                tint: c.tint,
                vibrance: c.vibrance,
                saturation: c.saturation,
            },
            detail: DetailDto {
                sharpness: de.sharpness,
                sharpen_radius: de.sharpen_radius,
            },
            geometry: GeometryDto {
                quarter_turns: g.quarter_turns,
                flip_horizontal: g.flip_horizontal,
                flip_vertical: g.flip_vertical,
                straighten: g.straighten,
                crop: g.crop.map(|c| CropDto {
                    x: c.x,
                    y: c.y,
                    width: c.width,
                    height: c.height,
                }),
            },
        }
    }
}

impl RecipeDto {
    /// Sanitized through the core, so stored files only ever hold in-range values.
    pub fn sanitized(&self) -> Self {
        RecipeDto::from(&sc::Recipe::from(self).sanitized())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_json_is_the_identity_recipe() {
        let dto: RecipeDto = serde_json::from_str("{}").unwrap();
        assert!(sc::Recipe::from(&dto).is_identity());
    }

    #[test]
    fn partial_json_fills_defaults_and_ignores_unknown_fields() {
        let dto: RecipeDto =
            serde_json::from_str(r#"{"light": {"exposure": 0.5}, "future": {"x": 1}}"#).unwrap();
        assert_eq!(dto.light.exposure, 0.5);
        assert_eq!(dto.detail.sharpen_radius, 1.0);
    }

    #[test]
    fn round_trips_through_the_core() {
        let mut dto = RecipeDto::default();
        dto.color.vibrance = 12.0;
        dto.geometry.crop = Some(CropDto {
            x: 0.1,
            y: 0.2,
            width: 0.5,
            height: 0.5,
        });
        assert_eq!(RecipeDto::from(&sc::Recipe::from(&dto)), dto);
    }

    #[test]
    fn sanitizing_clamps() {
        let mut dto = RecipeDto::default();
        dto.light.exposure = 50.0;
        assert_eq!(dto.sanitized().light.exposure, 5.0);
    }
}
