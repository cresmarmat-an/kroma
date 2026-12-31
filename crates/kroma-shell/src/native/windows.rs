//! Windows, spoken to directly where the window library doesn't reach.

use std::ffi::c_void;

use kroma_core::geometry::Point;
use kroma_core::window::WindowSettings;
use winit::platform::windows::{WindowAttributesExtWindows, WindowExtWindows};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Window, WindowAttributes};

use super::Manner;

/// `SW_SHOWNOACTIVATE`: shows a window and leaves the keyboard where it is.
const SHOW_WITHOUT_KEYBOARD: i32 = 4;

#[repr(C)]
#[derive(Default)]
struct Place {
    x: i32,
    y: i32,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn ShowWindow(window: *mut c_void, how: i32) -> i32;
    fn GetCursorPos(place: *mut Place) -> i32;
}

pub(crate) fn prepare(
    attributes: WindowAttributes,
    settings: &WindowSettings,
    see_through: bool,
) -> WindowAttributes {
    attributes
        .with_skip_taskbar(!settings.in_taskbar)
        .with_undecorated_shadow(settings.shadow.unwrap_or(false))
        // Direct3D puts its picture over this one, which would be black behind it.
        .with_no_redirection_bitmap(see_through)
}

pub(crate) fn show(window: &Window, manner: Manner) {
    if !manner.takes_focus
        && let Ok(handle) = window.window_handle()
        && let RawWindowHandle::Win32(handle) = handle.as_raw()
    {
        // SAFETY: the window is open as long as it is borrowed, and this is its own thread.
        unsafe { ShowWindow(handle.hwnd.get() as *mut c_void, SHOW_WITHOUT_KEYBOARD) };
    }
    // This does nothing to a window that shows already, but the library has to know.
    window.set_visible(true);
}

/// Whether the system can show what is behind a window. This one always can.
pub(crate) fn shows_behind(_: &Window) -> bool {
    true
}

/// Lies a window over a whole screen. Here, its place and size already do that.
pub(crate) fn set_covers(_: &Window, _: bool) -> bool {
    false
}

pub(crate) fn set_in_taskbar(window: &Window, shows: bool) {
    window.set_skip_taskbar(!shows);
}

pub(crate) fn set_shadow(window: &Window, shadow: Option<bool>, _: bool) {
    window.set_undecorated_shadow(shadow.unwrap_or(false));
}

/// Where the mouse is on all screens.
pub(crate) struct Mouse;

impl Mouse {
    pub fn connect(_: &Window) -> Option<Self> {
        Some(Self)
    }

    /// Where it is, in logical pixels from the corner of what is inside a window.
    pub fn over(&self, window: &Window) -> Option<Point> {
        let mut place = Place::default();
        // SAFETY: the system writes two numbers into a place for two numbers.
        if unsafe { GetCursorPos(&raw mut place) } == 0 {
            return None;
        }
        let corner = window.inner_position().ok()?;
        let scale = window.scale_factor() as f32;
        Some(Point::new(
            (place.x - corner.x) as f32 / scale,
            (place.y - corner.y) as f32 / scale,
        ))
    }
}
