//! What the function that describes a window works with.

use std::hash::Hash;
use std::rc::Rc;
use std::time::Duration;

use kroma_core::builder::Builder;
use kroma_core::geometry::Size;
use kroma_core::measured::Measured;
use kroma_core::style::Style;
use kroma_core::text::FontError;
use kroma_core::theme::Theme;

/**
    Describes a window from top to bottom. Every method adds something below what is already there,
    or beside it inside a [`Ui::row`].
*/
pub struct Ui<'a, 'b> {
    pub(crate) builder: &'a mut Builder<'b>,
}

impl Ui<'_, '_> {
    /// The theme at this place.
    pub fn theme(&self) -> &Theme {
        self.builder.theme()
    }

    /// The size of the window in logical pixels. To open it as large again later, multiply this by
    /// the [zoom](Ui::zoom).
    pub fn window_size(&self) -> Size {
        self.builder.window()
    }

    /**
        Adds a font while the app runs, from the bytes of its file. Returns the family names to use
        it by, as in `Style::new().font(&*names[0])`. Fonts that every window needs are better
        added before the start, with [`App::add_font`](crate::App::add_font).
    */
    pub fn add_font(&mut self, file: impl Into<Vec<u8>>) -> Result<Vec<String>, FontError> {
        self.builder.add_font(file.into())
    }

    /// The names of all fonts, added ones and the computer's own, in alphabetical order.
    pub fn font_names(&mut self) -> Rc<[String]> {
        self.builder.font_names()
    }

    /**
        Measures a text without showing it, in the font that a style names, or else in the
        theme's. Only line breaks in the text itself start a new line. The answer also knows where
        each letter is, so code that hears about a click can tell which one it hit:

        ```no_run
        # use kroma::{Painter, Role, State, Style, TextPlace};
        # kroma::run("Letters", move |ui| {
        let words = "Which letter?";
        let measured = ui.measure(words, &Style::new());
        let size = measured.size();
        let mut line = ui.custom(Role::Image, words).size(size.width, size.height);
        if let Some(at) = line.held_at() {
            println!("before letter {}", measured.index_at(at));
        }
        # line.draw(|_: &mut Painter, _: &State| {});
        # });
        ```
    */
    pub fn measure(&mut self, text: &str, style: &Style) -> Measured {
        self.builder.measure_text(text, style, None)
    }

    /// Measures a text whose lines break where they would be wider than `width`.
    pub fn measure_wrapped(&mut self, text: &str, style: &Style, width: f32) -> Measured {
        self.builder.measure_text(text, style, Some(width))
    }

    /// Uses another theme for everything `content` adds.
    pub fn themed(&mut self, theme: &Theme, content: impl FnOnce(&mut Ui)) {
        self.builder.with_theme(Rc::new(theme.clone()), |builder| {
            content(&mut Ui { builder })
        });
    }

    /**
        Names whatever is added next. Items of a list that can be sorted or shortened need a key,
        or the focus stays at a place in the list instead of moving with its item.
    */
    pub fn key(&mut self, key: impl Hash) -> &mut Self {
        self.builder.key(key);
        self
    }

    /// Runs the app's code again after some time even if the user does nothing, as for a clock.
    pub fn wake_after(&mut self, delay: Duration) {
        self.builder.wake_after(delay);
    }

    /**
        Runs the app's code again for the next frame, and says how many seconds have passed since
        the last one. Call it as long as something of your own is moving, and not after that, so
        the window can rest:

        ```no_run
        # fn main() -> kroma::Result {
        let mut left = 3.0;
        kroma::run("Countdown", move |ui| {
            if left > 0.0 {
                left -= ui.animate();
            }
            ui.heading(format!("{left:.1}"));
        })
        # }
        ```
    */
    pub fn animate(&mut self) -> f32 {
        self.builder.animate()
    }

    /**
        Whether the user turned movement off in their system. Kroma's own movement stops by itself
        then, and so do moving shaders. Read from Windows, macOS, iOS and Android.
    */
    pub fn wants_calm(&self) -> bool {
        self.builder.is_calm()
    }
}
