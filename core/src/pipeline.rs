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
    /// Most threads to use, the calling one included. `0` and `1` both mean only the calling
    /// thread. The result is the same for any number.
    pub threads: usize,
}

/// Applies `recipe` to `source` and returns the edited image. `source` is never modified.
///
/// The recipe is sanitized first, so any input is safe. Order: orientation, straighten, crop,
/// light, colour, sharpening.
pub fn render(source: &Image, recipe: &Recipe, options: &RenderOptions) -> Image {
    let recipe = recipe.sanitized();
    let threads = options.threads;
    let source_side = source.width().max(source.height());

    let working = match options.max_size {
        Some(max) => {
            let full_side = full_output_side(source, &recipe);
            let scale = (max as f32 / full_side as f32).min(1.0);
            let side = ((source_side as f32 * scale).ceil() as u32).max(1);
            resize_to_fit(source, side, threads)
        }
        None => source.copy(threads),
    };
    // Sharpening radius is defined on the full-size image; shrink it with the preview.
    let scale = working.width().max(working.height()) as f32 / source_side as f32;

    let mut img = geometry::apply(working, &recipe.geometry, threads);
    tone::apply(&mut img, &recipe.light, threads);
    color::apply(&mut img, &recipe.color, threads);
    detail::sharpen(
        &mut img,
        recipe.detail.sharpness,
        recipe.detail.sharpen_radius * scale,
        threads,
    );

    match options.max_size {
        Some(max) => resize_to_fit(&img, max, threads),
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
                ..RenderOptions::default()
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
                ..RenderOptions::default()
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
        let out = render(
            &src,
            &recipe,
            &RenderOptions {
                max_size: Some(1),
                ..RenderOptions::default()
            },
        );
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

    /// Deterministic noise, with some values outside `0.0..=1.0`.
    fn noise(w: u32, h: u32) -> Image {
        let mut state = 1u32;
        let mut next = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 16) as f32 / 65536.0 * 1.2 - 0.05
        };
        let pixels = (0..w * h).map(|_| [next(), next(), next()]).collect();
        Image::new(w, h, pixels)
    }

    /// A recipe in which every stage and every slider does something.
    fn everything() -> Recipe {
        use crate::recipe::{Color, Detail, Geometry, Light};
        Recipe {
            light: Light {
                exposure: 0.4,
                contrast: 30.0,
                highlights: -40.0,
                shadows: 35.0,
                whites: 10.0,
                blacks: -15.0,
            },
            color: Color {
                temperature: 20.0,
                tint: -10.0,
                vibrance: 30.0,
                saturation: 15.0,
            },
            detail: Detail {
                sharpness: 70.0,
                sharpen_radius: 1.7,
            },
            geometry: Geometry {
                quarter_turns: 1,
                flip_horizontal: true,
                flip_vertical: false,
                straighten: 3.3,
                crop: Some(Crop {
                    x: 0.05,
                    y: 0.1,
                    width: 0.9,
                    height: 0.85,
                }),
            },
        }
    }

    fn assert_threads_do_not_matter(src: &Image, recipe: &Recipe, max_size: Option<u32>) {
        let run = |threads| render(src, recipe, &RenderOptions { max_size, threads });
        let bits =
            |img: &Image| -> Vec<_> { img.pixels().iter().map(|p| p.map(f32::to_bits)).collect() };
        let single = run(1);
        for threads in [0, 2, 3, 7, 64] {
            let out = run(threads);
            assert_eq!(
                (out.width(), out.height()),
                (single.width(), single.height())
            );
            // Not assert_eq: it would print every pixel.
            assert!(
                bits(&out) == bits(&single),
                "{threads} threads, {max_size:?}, {}x{}",
                src.width(),
                src.height()
            );
        }
    }

    #[test]
    fn threads_do_not_change_a_single_bit() {
        // Large enough that every stage really uses several threads.
        let src = noise(1201, 803);
        for max_size in [None, Some(701)] {
            assert_threads_do_not_matter(&src, &everything(), max_size);
            assert_threads_do_not_matter(&src, &Recipe::default(), max_size);
        }
    }

    #[test]
    fn threads_do_not_change_tiny_or_narrow_images() {
        for (w, h) in [(1, 1), (2, 1), (1, 3), (5, 7), (100_003, 1), (3, 50_001)] {
            for max_size in [None, Some(1), Some(64)] {
                assert_threads_do_not_matter(&noise(w, h), &everything(), max_size);
            }
        }
    }
}
