//! Opens the window.

use std::fmt;

use kroma_core::builder::Builder;
use kroma_core::geometry::Size;
use kroma_core::theme::Theme;
use kroma_shell::{Options, ShellError};
use kroma_text::Text;

use crate::Ui;

/// Why an app could not start or had to stop.
#[derive(Debug)]
pub struct Error(ShellError);

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.0)
    }
}

/// What `main` returns in a Kroma app.
pub type Result<T = (), E = Box<dyn std::error::Error>> = std::result::Result<T, E>;

const FIRST_SIZE: Size = Size::new(720.0, 480.0);

/// A window that hasn't opened yet.
pub struct App {
    options: Options,
    text: Text,
    #[cfg(target_os = "android")]
    android: Option<kroma_shell::AndroidApp>,
}

/// Prepares a window with this title. Finish with [`App::run`].
pub fn app(title: impl Into<String>) -> App {
    App {
        options: Options {
            title: title.into(),
            size: FIRST_SIZE,
            theme: None,
        },
        text: Text::new(),
        #[cfg(target_os = "android")]
        android: None,
    }
}

/// Opens a window with the default theme and keeps it running until the user closes it.
#[cfg(not(target_os = "android"))]
pub fn run(title: impl Into<String>, view: impl FnMut(&mut Ui) + 'static) -> Result {
    app(title).run(view)
}

impl App {
    /// Sets the theme. Without one, the app follows the light or dark setting of the system.
    pub fn theme(mut self, theme: Theme) -> Self {
        self.options.theme = Some(theme);
        self
    }

    /// Sets the size of the window's inside in logical pixels.
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.options.size = Size::new(width, height);
        self
    }

    /// Adds a font from the bytes of its file, for use by its family name in a theme.
    pub fn add_font(mut self, file: impl Into<Vec<u8>>) -> Self {
        if self.text.add_font(file.into()).is_empty() {
            eprintln!("kroma: a font could not be read, so text falls back to the built-in one");
        }
        self
    }

    /// Passes on what Android gave the app. Without it, no window can open.
    #[cfg(target_os = "android")]
    pub fn android(mut self, android: kroma_shell::AndroidApp) -> Self {
        self.android = Some(android);
        self
    }

    /// Opens the window and keeps it running until the user closes it.
    pub fn run(self, mut view: impl FnMut(&mut Ui) + 'static) -> Result {
        let view = move |builder: &mut Builder| view(&mut Ui { builder });
        #[cfg(not(target_os = "android"))]
        let outcome = kroma_shell::run(self.options, self.text, view);
        #[cfg(target_os = "android")]
        let outcome = match self.android {
            Some(android) => kroma_shell::run(android, self.options, self.text, view),
            None => Err(ShellError::NoWindowSystem(
                "App::android was never called".into(),
            )),
        };
        Ok(outcome.map_err(Error)?)
    }
}
