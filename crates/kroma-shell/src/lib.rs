//! Opens Kroma's window and passes on what the user does in it. The window library and the
//! screen reader library are only named in here.

mod address;
#[cfg(target_os = "android")]
mod android;
mod app;
mod calm;
mod clicks;
mod clipboard;
mod edges;
mod events;
mod keyboard;
mod reader;
mod report;
mod space;
mod window;

use std::fmt;

use kroma_core::builder::Builder;
use kroma_core::geometry::Size;
use kroma_core::image::Image;
use kroma_core::theme::Theme;
use kroma_render::RenderError;
use kroma_text::Text;
use winit::event_loop::{ControlFlow, EventLoop};

use app::App;
use reader::Message;
pub use window::WindowHandle;
/// How other libraries know a window.
pub use winit::raw_window_handle;

/// What Android hands to an app when it starts.
#[cfg(target_os = "android")]
pub use winit::platform::android::activity::AndroidApp;

/// How the window starts out.
#[derive(Clone, Debug)]
pub struct Options {
    /// The words in the title bar.
    pub title: String,
    /// The size inside the frame, in logical pixels.
    pub size: Size,
    /// The theme, or nothing to follow the light or dark setting of the system.
    pub theme: Option<Theme>,
    /// The user can't make the window smaller than this.
    pub smallest: Option<Size>,
    /// The picture in the title bar and the task bar.
    pub icon: Option<Image>,
    /// Whether it starts as large as the screen allows.
    pub maximized: bool,
    /// Whether the system draws a title bar and a frame around it.
    pub decorations: bool,
    /// Turns the bytes of a PNG or JPEG file from the clipboard into a picture.
    pub read_image: fn(&[u8]) -> Option<Image>,
}

/// Why the window could not open or had to close.
#[derive(Clone, Debug, PartialEq)]
pub enum ShellError {
    /// The system has no window system Kroma can talk to, or it hung up.
    NoWindowSystem(String),
    /// The system refused to open the window.
    NoWindow(String),
    /// Nothing can be drawn.
    Render(RenderError),
}

impl fmt::Display for ShellError {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::NoWindowSystem(cause) => write!(formatter, "no window system: {cause}"),
            Self::NoWindow(cause) => write!(formatter, "the window didn't open: {cause}"),
            Self::Render(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for ShellError {}

impl From<RenderError> for ShellError {
    fn from(error: RenderError) -> Self {
        Self::Render(error)
    }
}

/// Opens a window and keeps it running until the user closes it.
#[cfg(not(target_os = "android"))]
pub fn run(
    options: Options,
    text: Text,
    view: impl FnMut(&mut Builder) + 'static,
) -> Result<(), ShellError> {
    start(EventLoop::with_user_event(), options, text, view)
}

/// Fills the screen and keeps running until Android ends the app.
#[cfg(target_os = "android")]
pub fn run(
    android: AndroidApp,
    options: Options,
    text: Text,
    view: impl FnMut(&mut Builder) + 'static,
) -> Result<(), ShellError> {
    use winit::platform::android::EventLoopBuilderExtAndroid;
    let mut events = EventLoop::with_user_event();
    events.with_android_app(android.clone());
    start(events, options, text, view)?;
    android::end_process(&android);
    Ok(())
}

fn start(
    mut events: winit::event_loop::EventLoopBuilder<Message>,
    options: Options,
    text: Text,
    view: impl FnMut(&mut Builder) + 'static,
) -> Result<(), ShellError> {
    let failed =
        |error: winit::error::EventLoopError| ShellError::NoWindowSystem(error.to_string());
    let events = events.build().map_err(failed)?;
    events.set_control_flow(ControlFlow::Wait);
    let mut app = App::new(options, text, Box::new(view), events.create_proxy());
    events.run_app(&mut app).map_err(failed)?;
    app.finish()
}
