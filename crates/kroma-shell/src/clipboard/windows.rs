//! The clipboard of Windows, spoken to directly.

use std::ffi::c_void;
use std::io::Error;
use std::thread;
use std::time::Duration;

use winit::event_loop::ActiveEventLoop;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

use super::Picture;

type Handle = *mut c_void;

/// `CF_UNICODETEXT`: text in UTF-16 that ends with a zero.
const UNICODE_TEXT: u32 = 13;
/// `CF_DIBV5` and `CF_DIB`: a picture as Windows keeps it. The first can be see-through.
const BITMAPS: [u32; 2] = [17, 8];
/// What browsers and drawing programs call a PNG file on the clipboard.
const PNG: &str = "PNG\0";
/// `GMEM_MOVEABLE`, which the clipboard asks for.
const MOVEABLE: u32 = 2;
/// Only one program can open the clipboard at a time, and some hold it for a moment.
const MOST_TRIES: u32 = 10;
const BETWEEN_TRIES: Duration = Duration::from_millis(5);

#[link(name = "user32")]
unsafe extern "system" {
    fn OpenClipboard(window: Handle) -> i32;
    fn CloseClipboard() -> i32;
    fn EmptyClipboard() -> i32;
    fn GetClipboardData(format: u32) -> Handle;
    fn SetClipboardData(format: u32, memory: Handle) -> Handle;
    fn RegisterClipboardFormatW(name: *const u16) -> u32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GlobalAlloc(flags: u32, bytes: usize) -> Handle;
    fn GlobalFree(memory: Handle) -> Handle;
    fn GlobalLock(memory: Handle) -> *mut c_void;
    fn GlobalUnlock(memory: Handle) -> i32;
    fn GlobalSize(memory: Handle) -> usize;
}

pub(super) struct System {
    window: Handle,
}

/// The clipboard while this program has it open.
struct Open;

impl Open {
    fn new(window: Handle) -> Result<Self, Error> {
        for tried in 1.. {
            // SAFETY: any window handle is allowed, and one that is gone only makes this fail.
            if unsafe { OpenClipboard(window) } != 0 {
                return Ok(Self);
            }
            if tried == MOST_TRIES {
                break;
            }
            thread::sleep(BETWEEN_TRIES);
        }
        Err(Error::last_os_error())
    }

    /// A copy of what the clipboard holds in some format.
    fn get(&self, format: u32) -> Option<Vec<u8>> {
        // SAFETY: the clipboard is open, and it owns the memory until it is closed. Only as many
        // bytes are read as the memory has.
        unsafe {
            let memory = GetClipboardData(format);
            if memory.is_null() {
                return None;
            }
            let bytes: *const u8 = GlobalLock(memory).cast();
            if bytes.is_null() {
                return None;
            }
            let copy = std::slice::from_raw_parts(bytes, GlobalSize(memory)).to_vec();
            GlobalUnlock(memory);
            Some(copy)
        }
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: this value only exists while the clipboard is open.
        unsafe { CloseClipboard() };
    }
}

impl System {
    pub fn connect(_: &ActiveEventLoop, window: &Window) -> Option<Self> {
        match window.window_handle().ok()?.as_raw() {
            RawWindowHandle::Win32(handle) => Some(Self {
                window: handle.hwnd.get() as Handle,
            }),
            _ => None,
        }
    }

    pub fn read(&mut self) -> Option<String> {
        let open = Open::new(self.window).ok()?;
        let bytes = open.get(UNICODE_TEXT)?;
        let (units, _) = bytes.as_chunks::<2>();
        let units: Vec<u16> = units.iter().map(|&unit| u16::from_ne_bytes(unit)).collect();
        let end = units.iter().position(|&unit| unit == 0);
        Some(String::from_utf16_lossy(
            &units[..end.unwrap_or(units.len())],
        ))
    }

    /// A PNG file if there is one, because that says best what is see-through.
    pub fn read_image(&mut self) -> Option<Picture> {
        let name: Vec<u16> = PNG.encode_utf16().collect();
        // SAFETY: the name ends with a zero.
        let png = unsafe { RegisterClipboardFormatW(name.as_ptr()) };
        let open = Open::new(self.window).ok()?;
        if let Some(file) = open.get(png) {
            return Some(Picture::File(file));
        }
        let bitmap = BITMAPS.into_iter().find_map(|format| open.get(format));
        bitmap.map(Picture::Bitmap)
    }

    pub fn write(&mut self, text: &str) -> Result<(), String> {
        let units = text.encode_utf16().chain([0]);
        let bytes: Vec<u8> = units.flat_map(u16::to_ne_bytes).collect();
        put(self.window, UNICODE_TEXT, &bytes).map_err(|error| error.to_string())
    }
}

fn put(window: Handle, format: u32, bytes: &[u8]) -> Result<(), Error> {
    let _open = Open::new(window)?;
    // SAFETY: the memory is as large as what is copied into it. The clipboard owns it once
    // `SetClipboardData` has worked, and until then it is freed here.
    unsafe {
        if EmptyClipboard() == 0 {
            return Err(Error::last_os_error());
        }
        let memory = GlobalAlloc(MOVEABLE, bytes.len());
        if memory.is_null() {
            return Err(Error::last_os_error());
        }
        let place: *mut u8 = GlobalLock(memory).cast();
        if !place.is_null() {
            bytes.as_ptr().copy_to_nonoverlapping(place, bytes.len());
            GlobalUnlock(memory);
            if !SetClipboardData(format, memory).is_null() {
                return Ok(());
            }
        }
        let error = Error::last_os_error();
        GlobalFree(memory);
        Err(error)
    }
}

#[cfg(test)]
mod tests {
    use std::ptr::null_mut;

    use super::*;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn CreateWindowExW(
            extended_style: u32,
            class: *const u16,
            name: *const u16,
            style: u32,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            parent: Handle,
            menu: Handle,
            instance: Handle,
            parameter: *const c_void,
        ) -> Handle;
    }

    /// `HWND_MESSAGE`: the parent of windows that never show.
    const NEVER_SHOWN: Handle = -3_isize as Handle;

    #[test]
    fn copied_text_comes_back() {
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        // SAFETY: the class name ends with a zero, and every other pointer may be null.
        let window = unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                std::ptr::null(),
                0,
                0,
                0,
                0,
                0,
                NEVER_SHOWN,
                null_mut(),
                null_mut(),
                std::ptr::null(),
            )
        };
        assert!(!window.is_null(), "{}", Error::last_os_error());
        let mut system = System { window };
        for text in ["Grüße, 世界 👩‍🚀", ""] {
            system.write(text).expect("the clipboard takes text");
            assert_eq!(system.read().as_deref(), Some(text));
        }
        assert!(system.read_image().is_none(), "text is no picture");

        let bitmap = super::super::dib::tests::two_pixels();
        put(window, BITMAPS[1], &bitmap).expect("the clipboard takes pictures");
        let Some(Picture::Bitmap(read)) = system.read_image() else {
            panic!("there is a bitmap");
        };
        // Windows may hand it over in its newer form, with a longer header.
        let picture = super::super::dib::read(&read).expect("it can be read");
        assert_eq!((picture.width(), picture.height()), (2, 1));
        assert_eq!(picture.pixels(), [255, 0, 0, 255, 0, 0, 255, 255]);
    }
}
