//! What the window tells the app besides clicks, and what the app wants from the window.

use std::path::PathBuf;
use std::rc::Rc;

use super::Engine;
use super::carry::Landed;
use crate::builder::Listeners;
use crate::geometry::{Point, Size};
use crate::id::Id;
use crate::image::Image;
use crate::input::{Event, Pointer, Sense};
use crate::keys::Keys;
use crate::theme::Theme;
use crate::typing::Typing;
use crate::window::{Catches, Screen};

/// What an app asked the window to do. Nothing in it means that it didn't ask.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Asks {
    /// Other words for the title bar.
    pub title: Option<String>,
    /// Whether to fill the whole screen.
    pub full_screen: Option<bool>,
    /// Whether to go down to the task bar.
    pub minimize: bool,
    /// Whether to be as large as the screen allows.
    pub maximized: Option<bool>,
    /// Whether to follow the mouse until it is let go.
    pub drag: bool,
    /// Another size for the inside of the window, in logical pixels.
    pub size: Option<Size>,
    /// Where to put its top left corner, in logical pixels from the corner of a screen.
    pub position: Option<(Screen, Point)>,
    /// Whether to stay in front of other windows.
    pub on_top: Option<bool>,
    /// Which clicks to take.
    pub catches: Option<Catches>,
    /// Whether to be seen.
    pub visible: Option<bool>,
    /// Whether to come to the front and take the keyboard.
    pub focus: bool,
    /// An address to open in the browser or the mail program.
    pub address: Option<String>,
    /// Whether to close.
    pub close: bool,
    /// Whether a button of the app's own title bar was used to close.
    pub(crate) close_asked: bool,
    /// Another theme for the whole window. The engine takes it in by itself.
    pub(crate) theme: Option<Theme>,
    /// How much larger everything in the window should be. The engine takes that in too.
    pub(crate) zoom: Option<f32>,
}

/// What happened since the app's code ran last.
#[derive(Default)]
pub(crate) struct News {
    /// Shortcuts, and whether they come again because the keys are still held.
    pub keys: Vec<(Keys, bool)>,
    pub dropped: Vec<PathBuf>,
    pub close_asked: bool,
    pub pasted_text: Option<Rc<str>>,
    pub pasted_image: Option<Image>,
    pub landed: Option<Landed>,
    /// What was typed into controls that take it in by themselves.
    pub typed: Vec<(Id, Typing)>,
    /// Whether something about the window itself is different, such as where it is.
    pub about_window: bool,
}

impl News {
    /// Forgets what the app's code has just seen, and says whether there was anything.
    pub fn finish(&mut self) -> bool {
        let Self {
            keys,
            dropped,
            close_asked,
            pasted_text,
            pasted_image,
            landed,
            typed,
            about_window,
        } = std::mem::take(self);
        close_asked
            || !keys.is_empty()
            || !dropped.is_empty()
            || pasted_text.is_some()
            || pasted_image.is_some()
            || landed.is_some()
            || !typed.is_empty()
            || about_window
    }
}

impl Engine {
    /**
        What the app has asked for since the last call. A window that another one opened closes by
        itself once the app's code lets go of it, so this never says to close it.
    */
    pub fn take_asks(&mut self) -> Asks {
        let mut asks = std::mem::take(&mut self.asks);
        if self.own != Id::ROOT {
            self.asks.close = std::mem::take(&mut asks.close);
        }
        asks
    }

    /// Whether the app does something with text that is pasted outside a text field.
    pub fn wants_pasted_text(&self) -> bool {
        self.hears(self.watched.text)
    }

    /// Whether the app does something with a pasted picture.
    pub fn wants_pasted_image(&self) -> bool {
        self.hears(self.watched.images)
    }

    fn hears(&self, listeners: Listeners) -> bool {
        listeners.in_popup || (listeners.elsewhere && !self.has_dialog())
    }

    /**
        Tells the app's code about shortcuts, files, pasting and closing. Returns whether that needs a new
        frame, and the event if it is for something else.
    */
    pub(super) fn tell_with(&mut self, event: Event) -> (bool, Option<Event>) {
        match event {
            Event::KeysAgain(keys) => {
                let known = self.knows(&keys, true);
                if known {
                    self.news.keys.push((keys, true));
                    self.stale = true;
                }
                (known, None)
            }
            Event::Keys(keys) => {
                let known = self.knows(&keys, false);
                // The control doesn't hear a key that the app uses, but this one still lets Tab out.
                self.tab_leaves |= &*keys.key == "escape" && !self.has_popups();
                if known {
                    self.close_menus();
                    self.news.keys.push((keys, false));
                    self.stale = true;
                }
                (known, None)
            }
            Event::Dropped(file) => {
                self.news.dropped.push(file);
                self.stale = true;
                (true, None)
            }
            Event::Pasted(text) if !self.is_editing() => {
                let heard = self.wants_pasted_text();
                if heard {
                    self.news.pasted_text = Some(text);
                    self.stale = true;
                }
                (heard, None)
            }
            Event::PastedImage(image) => {
                let heard = self.wants_pasted_image();
                if heard {
                    self.news.pasted_image = Some(image);
                    self.stale = true;
                }
                (heard, None)
            }
            Event::Modifiers(modifiers) => (self.hold(modifiers), None),
            Event::CloseAsked if self.watched.closing => {
                self.news.close_asked = true;
                self.stale = true;
                (true, None)
            }
            Event::CloseAsked => {
                self.asks.close = true;
                // Whoever opened the window has to hear it.
                self.stale = true;
                (true, None)
            }
            event => (false, Some(event)),
        }
    }

    /// Lets a press on something that stands for the title bar do what a title bar does.
    pub(super) fn grab_window(&mut self, event: &Event) -> bool {
        let twice = match event {
            Event::Down(Pointer::Mouse) => false,
            Event::DownAgain(Pointer::Mouse, 2) => true,
            _ => return false,
        };
        let on = self.input.target_at(Pointer::Mouse, &self.targets);
        let target = self.targets.iter().find(|target| Some(target.id) == on);
        if target.is_none_or(|target| target.sense != Sense::Window) {
            return false;
        }
        if twice {
            self.asks.maximized = Some(!self.maximized);
        } else {
            self.asks.drag = true;
        }
        true
    }

    /// Whether the text that has the keyboard needs these keys. One line has no use for those that
    /// go up and down, so a list below a search can use them.
    fn keeps(&self, keys: &Keys) -> bool {
        let goes_to_lines = matches!(&*keys.key, "up" | "down" | "pageup" | "pagedown");
        keys.belongs_to_text() && !(goes_to_lines && self.writes_one_line())
    }

    /// Whether the app gave these keys a meaning that counts right now.
    fn knows(&self, keys: &Keys, again: bool) -> bool {
        let is_escape = &*keys.key == "escape" && self.has_popups();
        let has_more = keys.alt || keys.shift;
        let copies = keys.command && !has_more && matches!(&*keys.key, "a" | "c");
        if is_escape || (self.is_editing() && self.keeps(keys)) || (self.is_reading() && copies) {
            return false;
        }
        // Behind a dialog nothing works, and shortcuts are no exception.
        let covered = self.has_dialog();
        let mut watched = self.watched.keys.iter();
        watched.any(|known| {
            known.keys.match_with(keys) && (known.in_popup || !covered) && (known.repeats || !again)
        })
    }
}
