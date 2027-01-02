//! What typing and clicking mean for the text fields of a window.

use std::time::Duration;

use super::Engine;
use crate::edit::{Edit, Goal, Grain};
use crate::geometry::Point;
use crate::id::Id;
use crate::input::{Event, Held, Key, Pointer, Sense, Shortcut, Target};

/// Time between a blinking caret's two states.
const BLINK: Duration = Duration::from_millis(530);
/// A caret stops blinking after a while, so a window left alone needs no more frames. The number
/// is even, because it has to stop while the caret shows.
const MOST_BLINKS: u32 = 20;

/// Whether the caret shows right now, and how often that will still change.
#[derive(Clone, Copy, Debug)]
pub(super) struct Blink {
    pub shows: bool,
    left: u32,
}

impl Blink {
    pub const START: Self = Self {
        shows: true,
        left: MOST_BLINKS,
    };

    /// When the caret has to change next.
    pub fn next(&self) -> Option<Duration> {
        (self.left > 0).then_some(BLINK)
    }
}

impl Engine {
    /// Shows a hidden caret, or hides it. Call this when [`super::Frame::blink_after`] has passed.
    pub fn blink(&mut self) {
        self.blink.left = self.blink.left.saturating_sub(1);
        self.blink.shows = !self.blink.shows || self.blink.left == 0;
    }

    /// Text the user copied since the last call. It belongs on the system's clipboard.
    pub fn take_copied(&mut self) -> Option<String> {
        self.editors.copied.take()
    }

    /// Whether the user is in something that takes text, so what they type goes somewhere.
    pub fn is_editing(&self) -> bool {
        let written_in = self.writes_in();
        let target = self
            .targets
            .iter()
            .find(|target| Some(target.id) == written_in);
        target.is_some_and(|target| {
            target.types || (target.sense.edits() && !self.is_read_only(target))
        })
    }

    /**
        Whether Enter means something each time that it comes again while it is held, as in a text
        with many lines. Elsewhere it clicks or sends, and once is enough.
    */
    pub fn repeats_enter(&self) -> bool {
        let written_in = self.writes_in();
        let target = self
            .targets
            .iter()
            .find(|target| Some(target.id) == written_in);
        target.is_some_and(|target| {
            let breaks_lines =
                target.sense == Sense::Write && !self.editors.sends_on_enter(target.id);
            target.types || breaks_lines
        })
    }

    pub(super) fn is_read_only(&self, field: &Target) -> bool {
        let shown = self.tree.nodes[field.node].element.field.as_ref();
        shown.is_some_and(|shown| shown.read_only)
    }

    /// Whether the user is on words that can be selected, but not changed.
    pub(super) fn is_reading(&self) -> bool {
        self.focused_field().is_some() && !self.is_editing()
    }

    pub(super) fn focused_field(&self) -> Option<Id> {
        let focus = self.input.focus()?;
        self.field(focus).map(|field| field.id)
    }

    /// Whether the user is in a text field that has only one line.
    pub(super) fn writes_one_line(&self) -> bool {
        let field = self.focused_field().and_then(|id| self.field(id));
        field.is_some_and(|field| field.sense == Sense::Edit)
    }

    fn field(&self, id: Id) -> Option<&Target> {
        self.targets
            .iter()
            .find(|target| target.id == id && target.sense.selects())
    }

    /// Notes what an event does to the focused text field. The rest is for all other elements.
    pub(super) fn edit_with(&mut self, event: Event) -> (bool, Option<Event>) {
        if let Event::SetText(id, text) = event {
            let known = self.field(id).is_some();
            if known {
                self.wait(id, Edit::Replace(text));
            }
            return (known, None);
        }
        if let Event::Select(id, selection) = event {
            let known = self.field(id).is_some();
            if known {
                self.wait(id, Edit::Select(selection));
            }
            return (known, None);
        }
        let Some(field) = self.focused_field() else {
            return (false, Some(event));
        };
        let is_plain_text = self
            .field(field)
            .is_some_and(|field| field.sense == Sense::Read);
        let edit = match event {
            Event::Key { key, down, held } if is_plain_text => {
                // Without a caret, a key only means something if it changes the selection.
                let edit = edit_of(key, held).filter(|_| held.shift);
                match edit.filter(|edit| matches!(edit, Edit::Go { .. })) {
                    Some(edit) => down.then_some(edit),
                    None => return (false, Some(event)),
                }
            }
            Event::Typed(_) | Event::Composing(..) if is_plain_text => {
                return (false, Some(event));
            }
            Event::Key { key: Key::Tab, .. } if !self.keeps_tab() => {
                return (false, Some(event));
            }
            Event::Key { key, .. } if !self.input.uses_key(key, &self.targets) => {
                // Whoever can't use a mouse has to get out again: Escape, and then Tab.
                self.tab_leaves |= key == Key::Escape;
                return (false, Some(event));
            }
            Event::Key { down: false, .. } => None,
            Event::Key { key, held, .. } => edit_of(key, held),
            Event::Typed(text) => Some(Edit::Type(text)),
            Event::Composing(text, caret) => Some(Edit::Compose(text, caret)),
            Event::Pasted(text) => Some(Edit::Paste(text)),
            Event::Shortcut(shortcut) => Some(match shortcut {
                Shortcut::SelectAll => Edit::SelectAll,
                Shortcut::Copy => Edit::Copy,
                Shortcut::Cut => Edit::Cut,
                Shortcut::Undo => Edit::Undo,
                Shortcut::Redo => Edit::Redo,
            }),
            event => return (false, Some(event)),
        };
        let edits = edit.is_some();
        if let Some(edit) = edit {
            self.tab_leaves = false;
            self.wait(field, edit);
        }
        (edits, None)
    }

    /// Moves the caret to a pointer that went down on a text field, or selects up to it.
    pub(super) fn point_with(&mut self, event: &Event, tapped: Option<Id>) {
        let (pointer, clicks) = match *event {
            // A finger might be about to scroll, so it only counts once it is let go.
            Event::Up(pointer @ Pointer::Finger(_)) => (pointer, 1),
            Event::Down(pointer @ Pointer::Mouse) => (pointer, 1),
            Event::DownAgain(pointer @ Pointer::Mouse, clicks) => (pointer, clicks),
            Event::Up(Pointer::Mouse) | Event::Left(Pointer::Mouse) => {
                self.editors.let_go();
                return;
            }
            Event::Moved(Pointer::Mouse, _) => {
                let field = self.input.held(Pointer::Mouse);
                if let Some(id) = field.filter(|id| self.editors.is_held(*id))
                    && let Some(at) = self.point_on_text(id, Pointer::Mouse)
                {
                    self.wait(id, Edit::Pull { at });
                }
                return;
            }
            _ => return,
        };
        let id = match pointer {
            Pointer::Mouse => self.input.held(pointer),
            Pointer::Finger(_) => tapped,
        };
        let Some(id) = id.filter(|id| self.field(*id).is_some()) else {
            return;
        };
        if let Some(at) = self.point_on_text(id, pointer) {
            let grain = match clicks {
                0 | 1 => Grain::Letter,
                2 => Grain::Word,
                _ => Grain::All,
            };
            self.wait(
                id,
                Edit::Press {
                    at,
                    grain,
                    select: self.held.shift,
                },
            );
        }
    }

    /// Brings text fields up to date after the focus may have moved. Returns whether it did.
    pub(super) fn change_field(&mut self, before: Option<Id>, by_keyboard: bool) -> bool {
        let now = self.writes_in();
        if before == now {
            return false;
        }
        self.stop_composing();
        self.tab_leaves = false;
        // The control's own code says how it looks with the keyboard and without.
        let is_own = |id: Option<Id>| id.is_some_and(|id| self.own_typing(id).is_some());
        let is_news = is_own(before) || is_own(now);
        self.stale |= is_news;
        if let Some(before) = before {
            self.editors.rest(before);
        }
        // Whatever was selected in plain text is not wanted any more.
        if let Some(before) = before.filter(|_| !by_keyboard) {
            let was_read = self
                .field(before)
                .is_some_and(|field| field.sense == Sense::Read);
            if was_read {
                self.wait(before, Edit::Deselect);
            }
        }
        // Someone who comes with the keyboard mostly wants to type something else.
        let now = now.filter(|now| by_keyboard && self.field(*now).is_some());
        if let Some(now) = now.filter(|now| !self.editors.was_told(*now)) {
            self.wait(now, Edit::SelectAll);
        }
        self.blink = Blink::START;
        true
    }

    fn wait(&mut self, id: Id, edit: Edit) {
        self.editors.wait(id, edit);
        self.blink = Blink::START;
        self.stale = true;
    }

    /// Where on its text a pointer is over a field.
    fn point_on_text(&self, id: Id, pointer: Pointer) -> Option<Point> {
        let position = self.input.position(pointer).or(self.last_touch)?;
        let field = self.field(id)?;
        let point = field.transform.undo(position);
        let start = self.editors.start(id);
        Some(Point::new(
            point.x - field.area.x - start.x,
            point.y - field.area.y - start.y,
        ))
    }
}

fn edit_of(key: Key, held: Held) -> Option<Edit> {
    let to = match key {
        Key::Left if held.word => Goal::PreviousWord,
        Key::Right if held.word => Goal::NextWord,
        Key::Left => Goal::Left,
        Key::Right => Goal::Right,
        Key::Up => Goal::Up,
        Key::Down => Goal::Down,
        Key::Home if held.word => Goal::Start,
        Key::End if held.word => Goal::End,
        Key::Home => Goal::RowStart,
        Key::End => Goal::RowEnd,
        Key::Backspace | Key::Delete => {
            return Some(Edit::Erase {
                forward: key == Key::Delete,
                word: held.word,
            });
        }
        Key::Enter => return Some(Edit::Submit { shift: held.shift }),
        Key::Tab => return Some(Edit::Indent { back: held.shift }),
        // A space arrives as typed text too.
        _ => return None,
    };
    Some(Edit::Go {
        to,
        select: held.shift,
    })
}
