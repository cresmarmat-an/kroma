//! An easy, GPU-drawn UI framework for apps and tools of every kind.
//!
//! ```no_run
//! fn main() -> kroma::Result {
//!     let mut count = 0;
//!     kroma::run("Counter", move |ui| {
//!         ui.heading(format!("Count: {count}"));
//!         if ui.button("Add one").clicked() {
//!             count += 1;
//!         }
//!     })
//! }
//! ```
//!
//! The function you give to [`run`] describes the window. Kroma calls it again when something it
//! depends on changes, and sleeps in between. Keep your data in plain variables.

mod app;
mod controls;
mod image;
pub mod testing;
mod ui;
mod window;
mod windows;

#[cfg(not(target_os = "android"))]
pub use app::run;
pub use app::{App, Error, Result, app};
pub use controls::{
    Column, Container, Custom, Dialog, DropZone, Part, Response, Side, Sorted, Span, Split, Table,
};
pub use image::{ImageError, jpeg, png};
pub use ui::Ui;
pub use windows::Window;

pub use kroma_core::color::{BLACK, CLEAR, Color, WHITE, rgb};
pub use kroma_core::cursor::Cursor;
pub use kroma_core::fill::Fill;
pub use kroma_core::geometry::{Area, Insets, Point, Size};
pub use kroma_core::image::{Image, WrongPixelCount};
pub use kroma_core::input::{Held, Key, Modifiers};
pub use kroma_core::layout::{Align, Justify, Length};
pub use kroma_core::look::{Field, Look, State};
pub use kroma_core::measured::Measured;
pub use kroma_core::paint::{Painter, TextPlace};
pub use kroma_core::path::{Path, Stroke, SvgPathError};
pub use kroma_core::semantics::{Role, Value};
pub use kroma_core::shader::{Grid, Inputs, Shader};
pub use kroma_core::style::{Blend, Border, Shadow, Style, Visual};
pub use kroma_core::text::FontError;
pub use kroma_core::theme::{BUILT_IN_FONT, MONOSPACE_FONT, SERIF_FONT, SYSTEM_FONT, Theme};
pub use kroma_core::typing::{Selection, Typing};
pub use kroma_core::wake::Waker;
pub use kroma_core::window::Screen;

pub use kroma_shell::{WindowHandle, raw_window_handle};

/// What Android hands to an app when it starts.
#[cfg(target_os = "android")]
pub use kroma_shell::AndroidApp;
