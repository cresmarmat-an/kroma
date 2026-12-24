//! What the function that describes a window works with.

use std::hash::Hash;
use std::rc::Rc;
use std::time::Duration;

use kroma_core::builder::Builder;
use kroma_core::geometry::Size;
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

    /// The size of the window in logical pixels.
    pub fn window_size(&self) -> Size {
        self.builder.window()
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
}
