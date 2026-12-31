//! What only some systems know about windows. Each system has a file of its own.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "linux")]
mod x11;

#[cfg(target_os = "macos")]
use macos as system;
#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
use none as system;
#[cfg(target_os = "windows")]
use windows as system;
#[cfg(target_os = "linux")]
use x11 as system;

pub(crate) use system::{
    Mouse, prepare, set_covers, set_in_taskbar, set_shadow, show, shows_behind,
};

/// What a window should be like when it shows.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(
    not(target_os = "linux"),
    expect(dead_code, reason = "others remember it")
)]
pub(crate) struct Manner {
    pub on_top: bool,
    pub covers_screen: bool,
    pub maximized: bool,
    pub in_taskbar: bool,
    pub takes_focus: bool,
}

/// Phones, where a window is always the whole screen.
#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
mod none {
    use kroma_core::geometry::Point;
    use kroma_core::window::WindowSettings;
    use winit::window::{Window, WindowAttributes};

    use super::Manner;

    pub fn prepare(attributes: WindowAttributes, _: &WindowSettings, _: bool) -> WindowAttributes {
        attributes
    }

    pub fn show(window: &Window, _: Manner) {
        window.set_visible(true);
    }

    pub fn shows_behind(_: &Window) -> bool {
        false
    }

    pub fn set_covers(_: &Window, _: bool) -> bool {
        false
    }

    pub fn set_in_taskbar(_: &Window, _: bool) {}

    pub fn set_shadow(_: &Window, _: Option<bool>, _: bool) {}

    pub struct Mouse;

    impl Mouse {
        pub fn connect(_: &Window) -> Option<Self> {
            None
        }

        pub fn over(&self, _: &Window) -> Option<Point> {
            None
        }
    }
}
