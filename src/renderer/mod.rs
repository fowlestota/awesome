//! A small batched 2D renderer built on `wgpu`.
//!
//! Record shapes and sprites into a [`Canvas`], then hand one or more
//! [`Layer`]s (a canvas plus the [`Camera`] to view it with) to the
//! [`Renderer`]. Layers and shapes are painted in the order they were added.
//!
//! World units are logical pixels, with +x to the right and +y down.

mod camera;
mod canvas;
mod font;
mod painter;
mod surface;

pub use camera::Camera;
pub use canvas::{Canvas, Color, TextureId};
pub use font::FontSize;
pub use painter::{Filter, Layer, Painter};
pub use surface::Renderer;
