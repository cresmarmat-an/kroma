//! macOS, spoken to directly where the window library doesn't reach.

use kroma_core::geometry::Point;
use kroma_core::window::WindowSettings;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{Encode, Encoding, msg_send};
use winit::platform::macos::{WindowAttributesExtMacOS, WindowExtMacOS};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Window, WindowAttributes};

use super::Manner;

/// `NSPoint`.
#[repr(C)]
struct Place {
    x: f64,
    y: f64,
}

// SAFETY: this is how Apple's headers lay it out and what they call it.
unsafe impl Encode for Place {
    const ENCODING: Encoding = Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]);
}

pub(crate) fn prepare(
    attributes: WindowAttributes,
    settings: &WindowSettings,
    _: bool,
) -> WindowAttributes {
    attributes.with_has_shadow(has_shadow(settings.shadow, settings.transparent))
}

/// The system draws the shadow of a see-through window once, around what it shows first.
fn has_shadow(wanted: Option<bool>, transparent: bool) -> bool {
    wanted.unwrap_or(!transparent)
}

pub(crate) fn show(window: &Window, manner: Manner) {
    match system_window(window).filter(|_| !manner.takes_focus) {
        // SAFETY: every window has this method. It takes nothing and returns nothing.
        Some(own) => unsafe { msg_send![&*own, orderFrontRegardless] },
        None => window.set_visible(true),
    }
}

/// The Dock shows apps and not windows.
/// Whether the system can show what is behind a window. This one always can.
pub(crate) fn shows_behind(_: &Window) -> bool {
    true
}

/// Lies a window over a whole screen. Here, its place and size already do that.
pub(crate) fn set_covers(_: &Window, _: bool) -> bool {
    false
}

pub(crate) fn set_in_taskbar(_: &Window, _: bool) {}

pub(crate) fn set_shadow(window: &Window, shadow: Option<bool>, transparent: bool) {
    window.set_has_shadow(has_shadow(shadow, transparent));
}

fn system_window(window: &Window) -> Option<Retained<AnyObject>> {
    let handle = window.window_handle().ok()?;
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return None;
    };
    let view: *mut AnyObject = handle.ns_view.as_ptr().cast();
    // SAFETY: the view lives as long as the window, which is borrowed, and has this method. It
    // returns an object or nothing. Kroma only gets here on the main thread.
    unsafe { msg_send![view, window] }
}

/// Where the mouse is, also while it is over other programs.
pub(crate) struct Mouse;

impl Mouse {
    pub fn connect(_: &Window) -> Option<Self> {
        Some(Self)
    }

    /// Where it is, in logical pixels from the corner of what is inside a window.
    pub fn over(&self, window: &Window) -> Option<Point> {
        let own = system_window(window)?;
        // SAFETY: every window has this method. It takes nothing and returns a point.
        let place: Place = unsafe { msg_send![&*own, mouseLocationOutsideOfEventStream] };
        // Here, heights are counted from the bottom.
        let height = f64::from(window.inner_size().height) / window.scale_factor();
        Some(Point::new(place.x as f32, (height - place.y) as f32))
    }
}
