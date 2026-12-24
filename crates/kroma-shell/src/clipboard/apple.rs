//! The clipboards of macOS and iOS, which Apple calls pasteboards.

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_foundation::NSString;
use winit::event_loop::ActiveEventLoop;
use winit::window::Window;

/// What Apple calls plain text.
#[cfg(target_os = "macos")]
const PLAIN_TEXT: &str = "public.utf8-plain-text";

pub(super) struct System(Retained<AnyObject>);

impl System {
    pub fn connect(_: &ActiveEventLoop, _: &Window) -> Option<Self> {
        #[cfg(target_os = "macos")]
        let class = class!(NSPasteboard);
        #[cfg(not(target_os = "macos"))]
        let class = class!(UIPasteboard);
        // SAFETY: both classes have this method, which returns an object or nothing. The event
        // loop only runs on the main thread, where Apple wants its interface to be used.
        let board: Option<Retained<AnyObject>> = unsafe { msg_send![class, generalPasteboard] };
        board.map(Self)
    }

    pub fn read(&mut self) -> Option<String> {
        #[cfg(target_os = "macos")]
        // SAFETY: the method takes a string and returns one, or nothing.
        let text: Option<Retained<NSString>> =
            unsafe { msg_send![&*self.0, stringForType: &*NSString::from_str(PLAIN_TEXT)] };
        #[cfg(not(target_os = "macos"))]
        // SAFETY: the method returns a string or nothing.
        let text: Option<Retained<NSString>> = unsafe { msg_send![&*self.0, string] };
        text.map(|text| text.to_string())
    }

    #[cfg(target_os = "macos")]
    pub fn write(&mut self, text: &str) -> Result<(), String> {
        let (text, kind) = (NSString::from_str(text), NSString::from_str(PLAIN_TEXT));
        // SAFETY: the first method takes nothing and returns a number, and the second one takes
        // two strings and says whether it worked.
        let written: bool = unsafe {
            let _: isize = msg_send![&*self.0, clearContents];
            msg_send![&*self.0, setString: &*text, forType: &*kind]
        };
        written
            .then_some(())
            .ok_or_else(|| "macOS refused the text".to_owned())
    }

    #[cfg(not(target_os = "macos"))]
    pub fn write(&mut self, text: &str) -> Result<(), String> {
        // SAFETY: the method takes a string and returns nothing.
        let () = unsafe { msg_send![&*self.0, setString: &*NSString::from_str(text)] };
        Ok(())
    }
}
