//! How much of a window there is to draw on, and which part of it nothing covers.

use kroma_core::engine::Viewport;
use kroma_core::geometry::{Insets, Size};
use winit::dpi::PhysicalSize;
use winit::window::Window;

pub(crate) struct Space {
    /// The whole window in physical pixels.
    pub pixels: PhysicalSize<u32>,
    pub viewport: Viewport,
}

impl Space {
    /// The space in a window, or nothing while it is minimized.
    pub fn of(window: &Window) -> Option<Self> {
        let pixels = whole(window);
        if pixels.width == 0 || pixels.height == 0 {
            return None;
        }
        let scale = window.scale_factor() as f32;
        Some(Self {
            pixels,
            viewport: Viewport {
                size: Size::new(pixels.width as f32 / scale, pixels.height as f32 / scale),
                scale,
                covered: covered(window, scale),
            },
        })
    }
}

/// An iPhone's window goes behind the clock and the rounded corners of the screen. The window
/// library calls only the part in between the inside of the window.
#[cfg(target_os = "ios")]
fn whole(window: &Window) -> PhysicalSize<u32> {
    window.outer_size()
}

#[cfg(target_os = "ios")]
fn covered(window: &Window, scale: f32) -> Insets {
    let (Ok(inside), Ok(outside)) = (window.inner_position(), window.outer_position()) else {
        return Insets::default();
    };
    let (free, whole) = (window.inner_size(), window.outer_size());
    let left = (inside.x - outside.x) as f32;
    let top = (inside.y - outside.y) as f32;
    let logical = |pixels: f32| pixels.max(0.0) / scale;
    Insets {
        left: logical(left),
        top: logical(top),
        right: logical(whole.width as f32 - free.width as f32 - left),
        bottom: logical(whole.height as f32 - free.height as f32 - top),
    }
}

#[cfg(not(target_os = "ios"))]
fn whole(window: &Window) -> PhysicalSize<u32> {
    window.inner_size()
}

#[cfg(not(target_os = "ios"))]
fn covered(_: &Window, _: f32) -> Insets {
    Insets::default()
}
