//! Shady 16's image edit pipeline.
//!
//! The core turns an [`Image`] plus a [`Recipe`] into a new [`Image`]. It never touches files,
//! never decodes or encodes, and has no dependencies, so it can run on the server, in tests and
//! later in WebAssembly unchanged.
//!
//! Pixels are linear-light RGB `f32` (Rec. 709 primaries). Convert from and to 8-bit sRGB with
//! [`Image::from_srgb8`] and [`Image::to_srgb8`].

mod color;
mod detail;
mod geometry;
mod image;
mod parallel;
mod pipeline;
mod recipe;
mod resize;
mod tone;

pub use crate::image::Image;
pub use crate::pipeline::{render, RenderOptions};
pub use crate::recipe::{Color, Crop, Detail, Geometry, Light, Recipe};
pub use crate::resize::{resize_to_fit, srgb8_to_fit};
