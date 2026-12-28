//! The window itself, for libraries that need to know it.

use std::fmt;
use std::sync::Arc;

use winit::raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle as RawHandle,
};
use winit::window::Window;

/**
    The window as other libraries know it. It keeps the window open, so let go of it when it is no
    longer needed.
*/
#[derive(Clone)]
pub struct WindowHandle(pub(crate) Arc<Window>);

impl fmt::Debug for WindowHandle {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("WindowHandle")
    }
}

impl HasWindowHandle for WindowHandle {
    fn window_handle(&self) -> Result<RawHandle<'_>, HandleError> {
        self.0.window_handle()
    }
}

impl HasDisplayHandle for WindowHandle {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.0.display_handle()
    }
}
