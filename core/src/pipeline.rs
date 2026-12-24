//! The full edit pipeline: geometry, light, colour, detail.

use crate::geometry::{self, straighten_scale};
use crate::image::Image;
use crate::recipe::Recipe;
use crate::resize::resize_to_fit;
use crate::{color, detail, tone};

/// How to render.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RenderOptions {
    /// Longest side of the output in pixels. `None` renders at full resolution (exports).
    /// With a limit, the source is downscaled first, so previews stay fast.
    pub max_size: Option<u32>,
}

/// Applies `recipe` to `source` and returns the edited image. `source` is never modified.
///
/// The recipe is sanitized first, so any input is safe. Order: orientation, straighten, crop,
/// light, colour, sharpening.
pub fn render(source: &Image, recipe: &Recipe, options: &RenderOptions) -> Image {
    let recipe = recipe.sanitized();
    let source_side = source.width().max(source.height());

    let working = match options.max_size {
        Some(max) => {
            let full_side = full_output_side(source, &recipe);
            let scale = (max as f32 / full_side as f32).min(1.0);
            let side = ((source_side as f32 * scale).ceil() as u32).max(1);
            resize_to_fit(source, side)
        }
        None => source.clone(),
    };
    // Sharpening radius is defined on the full-size image; shrink it with the preview.
    let scale = working.width().max(working.height()) as f32 / source_side as f32;

    let mut img = geometry::apply(working, &recipe.geometry);
    tone::apply(&mut img, &recipe.light);
    color::apply(&mut img, &recipe.color);
    detail::sharpen(
        &mut img,
        recipe.detail.sharpness,
        recipe.detail.sharpen_radius * scale,
    );

    match options.max_size {
        Some(max) => resize_to_fit(&img, max),
        None => img,
    }
}

/// Longest side the output would have at full resolution.
fn full_output_side(source: &Image, recipe: &Recipe) -> u32 {
    let g = &recipe.geometry;
    let (mut w, mut h) = (source.width() as f32, source.height() as f32);
    if g.quarter_turns % 2 == 1 {
        std::mem::swap(&mut w, &mut h);
    }
    let s = straighten_scale(w as u32, h as u32, g.straighten);
    let (cw, ch) = g.crop.map_or((1.0, 1.0), |c| (c.width, c.height));
    ((w * s * cw).max(h * s * ch).round() as u32).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recipe::Crop;

    fn gradient(w: u32, h: u32) -> Image {
        let pixels = (0..w * h)
            .map(|i| {
                let x = (i % w) as f32 / w as f32;
                let y = (i / w) as f32 / h as f32;
                [x, y, 0.5]
            })
            .collect();
        Image::new(w, h, pixels)
    }

    #[test]
    fn identity_recipe_returns_the_source() {
        let src = gradient(64, 48);
        let out = render(&src, &Recipe::default(), &RenderOptions::default());
        assert_eq!(out, src);
    }

    #[test]
    fn preview_respects_max_size() {
        let src = gradient(400, 300);
        let out = render(
            &src,
            &Recipe::default(),
            &RenderOptions {
                max_size: Some(100),
            },
        );
        assert_eq!((out.width(), out.height()), (100, 75));
    }

    #[test]
    fn preview_of_a_crop_keeps_detail_from_the_source() {
        let src = gradient(400, 300);
        let mut recipe = Recipe::default();
        recipe.geometry.crop = Some(Crop {
            x: 0.0,
            y: 0.0,
            width: 0.5,
            height: 0.5,
        });
        let out = render(
            &src,
            &recipe,
            &RenderOptions {
                max_size: Some(200),
            },
        );
        // The crop is 200x150 at full size, so the preview can show it 1:1.
        assert_eq!((out.width(), out.height()), (200, 150));
    }

    #[test]
    fn rotation_and_crop_compose() {
        let src = gradient(40, 20);
        let mut recipe = Recipe::default();
        recipe.geometry.quarter_turns = 1;
        recipe.geometry.crop = Some(Crop {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 0.5,
        });
        let out = render(&src, &recipe, &RenderOptions::default());
        assert_eq!((out.width(), out.height()), (20, 20));
    }

    #[test]
    fn hostile_recipe_does_not_panic() {
        let src = gradient(17, 9);
        let mut recipe = Recipe::default();
        recipe.light.exposure = f32::INFINITY;
        recipe.light.contrast = f32::NAN;
        recipe.color.saturation = 1e9;
        recipe.detail.sharpness = 100.0;
        recipe.detail.sharpen_radius = 3.0;
        recipe.geometry.straighten = 45.0;
        recipe.geometry.quarter_turns = 255;
        recipe.geometry.crop = Some(Crop {
            x: 0.999,
            y: 0.999,
            width: 0.0,
            height: f32::NAN,
        });
        let out = render(&src, &recipe, &RenderOptions { max_size: Some(1) });
        assert!(out.width() >= 1 && out.height() >= 1);
        assert!(out.to_srgb8().len() == out.width() as usize * out.height() as usize * 3);
    }

    #[test]
    fn one_pixel_image_survives_every_edit() {
        let src = Image::filled(1, 1, [0.4, 0.3, 0.2]);
        let mut recipe = Recipe::default();
        recipe.light.contrast = 50.0;
        recipe.detail.sharpness = 80.0;
        recipe.geometry.straighten = 10.0;
        recipe.geometry.quarter_turns = 1;
        let out = render(&src, &recipe, &RenderOptions::default());
        assert_eq!((out.width(), out.height()), (1, 1));
    }
}
