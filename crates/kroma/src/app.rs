//! Opens the window.

use std::fmt;

use kroma_core::builder::Builder;
use kroma_core::geometry::Size;
use kroma_core::image::Image;
use kroma_core::text::{FontError, TextEngine};
use kroma_core::theme::Theme;
use kroma_core::window::WindowSettings;
use kroma_shell::{Options, ShellError};
use kroma_text::Text;

use crate::image::{jpeg, png};
use crate::{Ui, Window};

/// Why an app could not start or had to stop.
pub struct Error(ShellError);

/// `main` prints its error this way, so it is written for people too.
impl fmt::Debug for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}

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

/// A window that hasn't opened yet.
pub struct App {
    options: Options,
    text: Text,
    broken_font: Option<FontError>,
    #[cfg(target_os = "android")]
    android: Option<kroma_shell::AndroidApp>,
}

/// Prepares a window with this title. Finish with [`App::run`].
pub fn app(title: impl Into<String>) -> App {
    App {
        options: Options {
            window: WindowSettings::new(title.into()),
            theme: None,
            read_image: |file| png(file).or_else(|_| jpeg(file)).ok(),
        },
        text: Text::new(),
        broken_font: None,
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
        self.options.window.size = Size::new(width, height);
        self
    }

    /// Keeps the user from making the window smaller than this, in logical pixels.
    pub fn min_size(mut self, width: f32, height: f32) -> Self {
        self.options.window.smallest = Some(Size::new(width, height));
        self
    }

    /// Sets the picture in the title bar and the task bar, as far as the system shows one.
    pub fn icon(mut self, icon: Image) -> Self {
        self.options.window.icon = Some(icon);
        self
    }

    /// Starts with the window as large as the screen allows. [`App::size`] is what it goes back to.
    pub fn maximized(mut self, maximized: bool) -> Self {
        self.options.window.maximized = maximized;
        self
    }

    /**
        Changes what the window is like beyond what the other methods here say:

        ```no_run
        # fn main() -> kroma::Result {
        kroma::app("Clock")
            .decorations(false)
            .window(|window| window.transparent(true).on_top(true))
            .run(|ui| {
                ui.text("12:30");
            })
        # }
        ```
    */
    pub fn window(mut self, change: impl FnOnce(Window) -> Window) -> Self {
        self.options.window = change(Window::with(self.options.window)).into_settings();
        self
    }

    /**
        Leaves out the system's title bar and frame when it is `false`, for an app that draws its
        own. The user can still resize the window at its edges. A bar like this takes the place of
        the title bar:

        ```no_run
        # fn main() -> kroma::Result {
        kroma::app("Studio").decorations(false).run(|ui| {
            ui.margin(0.0);
            ui.bar(|ui| {
                ui.text("Studio");
                ui.spacer();
                ui.window_buttons();
            })
            .padding(6.0)
            .moves_window();
        })
        # }
        ```
    */
    pub fn decorations(mut self, decorations: bool) -> Self {
        self.options.window.decorations = decorations;
        self
    }

    /**
        Adds a font from the bytes of its file, for use by its family name in a theme or a style.
        If the file can't be read, [`App::run`] says so instead of opening the window.
    */
    pub fn add_font(mut self, file: impl Into<Vec<u8>>) -> Self {
        if let Err(error) = self.text.add_font(file.into()) {
            self.broken_font.get_or_insert(error);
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
        if let Some(error) = self.broken_font {
            return Err(error.into());
        }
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
