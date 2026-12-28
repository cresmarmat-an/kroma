//! What the window tells the app besides clicks, and what the app wants from the window.

use std::path::PathBuf;

use super::Engine;
use crate::input::Event;
use crate::keys::Keys;
use crate::theme::Theme;

/// What an app asked the window to do. Nothing in it means that it didn't ask.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Asks {
    /// Other words for the title bar.
    pub title: Option<String>,
    /// Whether to fill the whole screen.
    pub full_screen: Option<bool>,
    /// An address to open in the browser or the mail program.
    pub address: Option<String>,
    /// Whether to close.
    pub close: bool,
    /// Another theme for the whole window. The engine takes it in by itself.
    pub(crate) theme: Option<Theme>,
}

/// What happened since the app's code ran last.
#[derive(Default)]
pub(crate) struct News {
    pub keys: Vec<Keys>,
    pub dropped: Vec<PathBuf>,
    pub close_asked: bool,
}

impl News {
    /// Forgets what the app's code has just seen, and says whether there was anything.
    pub fn finish(&mut self) -> bool {
        let any = self.close_asked || !self.keys.is_empty() || !self.dropped.is_empty();
        self.keys.clear();
        self.dropped.clear();
        self.close_asked = false;
        any
    }
}

impl Engine {
    /// What the app has asked for since the last call.
    pub fn take_asks(&mut self) -> Asks {
        std::mem::take(&mut self.asks)
    }

    /**
        Tells the app's code about shortcuts, files and closing. Returns whether that needs a new
        frame, and the event if it is for something else.
    */
    pub(super) fn tell_with(&mut self, event: Event) -> (bool, Option<Event>) {
        match event {
            Event::Keys(keys) => {
                let known = self.knows(&keys);
                if known {
                    self.close_menus();
                    self.news.keys.push(keys);
                    self.stale = true;
                }
                (known, None)
            }
            Event::Dropped(file) => {
                self.news.dropped.push(file);
                self.stale = true;
                (true, None)
            }
            Event::Modifiers(modifiers) => (self.hold(modifiers), None),
            Event::CloseAsked if self.watched.closing => {
                self.news.close_asked = true;
                self.stale = true;
                (true, None)
            }
            Event::CloseAsked => {
                self.asks.close = true;
                (true, None)
            }
            event => (false, Some(event)),
        }
    }

    /// Whether the app gave these keys a meaning that counts right now.
    fn knows(&self, keys: &Keys) -> bool {
        let is_escape = &*keys.key == "escape" && self.has_popups();
        if is_escape || (self.is_editing() && keys.belongs_to_text()) {
            return false;
        }
        // Behind a dialog nothing works, and shortcuts are no exception.
        let covered = self.has_dialog();
        let mut watched = self.watched.keys.iter();
        watched.any(|(known, in_popup)| known.match_with(keys) && (*in_popup || !covered))
    }
}
