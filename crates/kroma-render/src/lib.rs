//! Draws Kroma's frames with the GPU. wgpu is only named in here.

mod atlas;
mod backdrop;
mod batch;
mod gpu;
mod gradient;
mod mask;
mod offscreen;
mod packer;
mod pictures;
mod pipeline;
mod renderer;
mod shades;
mod space;
mod stops;
mod users;
mod window;

pub use gpu::RenderError;
pub use offscreen::Offscreen;
/// The GPU library, for code that hands Kroma a window or draws a 3D scene of its own.
pub use wgpu;
pub use window::{Shown, Target, WindowRenderer};

use kroma_core::color::Color;
use kroma_core::paint::Primitive;

/// What to draw in one frame.
#[derive(Clone, Copy)]
pub struct Scene<'a> {
    /// The things to draw, from back to front.
    pub primitives: &'a [Primitive],
    /// What is behind them.
    pub background: Color,
    /// Physical pixels in one logical pixel.
    pub scale: f32,
}
