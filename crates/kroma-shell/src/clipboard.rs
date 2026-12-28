//! Copying and pasting between programs. Every system has a file of its own.

#[cfg(target_os = "android")]
mod android;
#[cfg(target_vendor = "apple")]
mod apple;
mod dib;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "linux")]
mod x11;

#[cfg(target_os = "android")]
use android::System;
#[cfg(target_vendor = "apple")]
use apple::System;
#[cfg(target_os = "linux")]
use linux::System;
#[cfg(target_os = "windows")]
use windows::System;

use kroma_core::image::Image;
use winit::event_loop::ActiveEventLoop;
use winit::window::Window;

/// How a picture lies on a clipboard.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) enum Picture {
    /// As a whole PNG or JPEG file.
    File(Vec<u8>),
    /// As Windows keeps pictures: a header, and the rows of pixels.
    Bitmap(Vec<u8>),
}

/// The system's clipboard. Where there is none, copied text stays inside the app.
pub(crate) struct Clipboard {
    system: Option<System>,
    own: String,
}

impl Clipboard {
    pub fn new(events: &ActiveEventLoop, window: &Window) -> Self {
        Self {
            system: System::connect(events, window),
            own: String::new(),
        }
    }

    /// The text on the clipboard, or nothing if there is something else on it.
    pub fn read(&mut self) -> Option<String> {
        match &mut self.system {
            Some(system) => system.read(),
            None => Some(self.own.clone()),
        }
    }

    /// The picture on the clipboard, if there is one that can be read.
    pub fn read_image(&mut self, decode: fn(&[u8]) -> Option<Image>) -> Option<Image> {
        match self.system.as_mut()?.read_image()? {
            Picture::File(bytes) => decode(&bytes),
            Picture::Bitmap(bytes) => dib::read(&bytes),
        }
    }

    pub fn write(&mut self, text: String) {
        match &mut self.system {
            Some(system) => {
                if let Err(cause) = system.write(&text) {
                    eprintln!("kroma: the text could not be copied: {cause}");
                }
            }
            None => self.own = text,
        }
    }
}

/// Linux has two window systems, and each has a clipboard.
#[cfg(target_os = "linux")]
mod linux {
    use smithay_clipboard::Clipboard as Wayland;
    use winit::event_loop::ActiveEventLoop;
    use winit::raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
    use winit::window::Window;

    use super::Picture;
    use super::x11::X11;

    pub(super) enum System {
        Wayland(Wayland),
        X11(X11),
    }

    impl System {
        pub fn connect(_: &ActiveEventLoop, window: &Window) -> Option<Self> {
            match window.display_handle().ok()?.as_raw() {
                RawDisplayHandle::Wayland(handle) => {
                    // SAFETY: the window library keeps its connection open until its event loop
                    // is dropped, and the clipboard lives in a window of that loop.
                    let wayland = unsafe { Wayland::new(handle.display.as_ptr()) };
                    Some(Self::Wayland(wayland))
                }
                _ => match X11::connect() {
                    Ok(x11) => Some(Self::X11(x11)),
                    Err(cause) => {
                        eprintln!("kroma: copied text stays inside the app: {cause}");
                        None
                    }
                },
            }
        }

        pub fn read(&mut self) -> Option<String> {
            match self {
                Self::Wayland(wayland) => wayland.load().ok(),
                Self::X11(x11) => x11.read(),
            }
        }

        pub fn read_image(&mut self) -> Option<Picture> {
            let bytes = match self {
                // The library for Wayland's clipboard only knows text. Most desktops also show
                // the clipboard to programs made for X11, and there it can be read.
                Self::Wayland(_) => X11::connect().ok()?.read_image(),
                Self::X11(x11) => x11.read_image(),
            };
            bytes.map(Picture::File)
        }

        pub fn write(&mut self, text: &str) -> Result<(), String> {
            match self {
                Self::Wayland(wayland) => {
                    wayland.store(text);
                    Ok(())
                }
                Self::X11(x11) => x11.write(text).map_err(|cause| cause.to_string()),
            }
        }
    }
}

/// Systems whose clipboard Kroma can't reach yet.
#[cfg(not(any(
    target_os = "android",
    target_os = "linux",
    target_os = "windows",
    target_vendor = "apple"
)))]
enum System {}

#[cfg(not(any(
    target_os = "android",
    target_os = "linux",
    target_os = "windows",
    target_vendor = "apple"
)))]
impl System {
    fn connect(_: &ActiveEventLoop, _: &Window) -> Option<Self> {
        None
    }

    fn read(&mut self) -> Option<String> {
        match *self {}
    }

    fn read_image(&mut self) -> Option<Picture> {
        match *self {}
    }

    fn write(&mut self, _: &str) -> Result<(), String> {
        match *self {}
    }
}
