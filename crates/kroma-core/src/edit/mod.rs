//! Typing, selecting and undoing in text that the user can change.

mod compare;
mod fields;
mod history;
mod indent;
mod line;
mod page;
mod reading;

use std::ops::Range;
use std::rc::Rc;

pub(crate) use fields::Editors;
pub use line::{Caret, Cluster, TextLine};
pub(crate) use page::{Page, Row, Stretch};

use crate::geometry::Point;
use compare::exactly_shared_ends;
use history::{History, Kind, Moment};
use indent::Indented;
use reading::{Measure, Reading};

/// How a letter of a secret text shows.
const DOT: char = '•';
/// What a tab turns into. The key itself goes to the next control, unless a text asks for it.
const TAB: &str = "    ";

/// What sort of text a field holds.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Manner {
    /// Whether it is a secret, such as a password.
    pub secret: bool,
    /// Whether it can have line breaks, and long lines go on below.
    pub many_lines: bool,
    /// Whether Enter sends a text with many lines, so only Shift and Enter break a line.
    pub enter_sends: bool,
    /// Whether it can only be read and copied.
    pub read_only: bool,
    /// Whether the user can take back what the app changes too.
    pub undoable: bool,
}

/// Something the user did to a text. It waits until the app's code hands over the text.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Edit {
    Type(Rc<str>),
    Paste(Rc<str>),
    /// Letters that the keyboard may still turn into others, and its own caret among them.
    Compose(Rc<str>, Option<usize>),
    /// Puts another text in place of the whole one.
    Replace(Rc<str>),
    Erase {
        forward: bool,
        word: bool,
    },
    Go {
        to: Goal,
        select: bool,
    },
    /// A pointer went down on the text.
    Press {
        at: Point,
        grain: Grain,
        select: bool,
    },
    /// It moved while it was held.
    Pull {
        at: Point,
    },
    SelectAll,
    /// Selects a certain part.
    Select(crate::typing::Selection),
    /// Selects nothing any more.
    Deselect,
    Copy,
    Cut,
    Undo,
    Redo,
    /// Enter, and whether Shift was held.
    Submit {
        shift: bool,
    },
    /// The Tab key, and whether Shift was held.
    Indent {
        back: bool,
    },
}

impl Edit {
    fn changes_text(&self) -> bool {
        match self {
            Self::Type(_)
            | Self::Paste(_)
            | Self::Compose(..)
            | Self::Replace(_)
            | Self::Erase { .. }
            | Self::Cut
            | Self::Undo
            | Self::Redo
            | Self::Submit { .. }
            | Self::Indent { .. } => true,
            Self::Go { .. } | Self::Press { .. } | Self::Pull { .. } => false,
            Self::SelectAll | Self::Select(_) | Self::Deselect | Self::Copy => false,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Goal {
    Left,
    Right,
    PreviousWord,
    NextWord,
    Up,
    Down,
    /// The ends of the row.
    RowStart,
    RowEnd,
    /// The ends of the text.
    Start,
    End,
}

/// What one, two and three clicks select.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Grain {
    Letter,
    Word,
    All,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Selection {
    /// The end that stays when the other one moves.
    anchor: usize,
    caret: Caret,
}

impl Selection {
    fn at(index: usize) -> Self {
        Self::over(index..index)
    }

    fn over(part: Range<usize>) -> Self {
        Self {
            anchor: part.start,
            caret: Caret {
                index: part.end,
                after_letter: part.end > part.start,
            },
        }
    }

    fn range(&self) -> Range<usize> {
        self.anchor.min(self.caret.index)..self.anchor.max(self.caret.index)
    }
}

#[derive(Clone, Debug)]
struct Composing {
    text: Rc<str>,
    caret: Option<usize>,
}

/// What a text field shows, besides its name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    /// What an empty field says about what belongs in it.
    pub hint: Rc<str>,
    /// Whether the text is a secret, such as a password.
    pub secret: bool,
    /// Whether it can have line breaks, and long lines go on below.
    pub many_lines: bool,
    /// Whether it can only be read and copied.
    pub read_only: bool,
    /// Whether long lines go on to the right, where the user can scroll, and not below.
    pub long_lines: bool,
    /// Whether the number of each line shows beside it.
    pub numbers: bool,
    /// The text, with dots for a secret one, and with what is still being composed.
    pub text: Rc<str>,
    /// The selected part.
    pub selected: Range<usize>,
    /// Where typing goes.
    pub caret: Caret,
    /// The part that is still being composed.
    pub composing: Range<usize>,
}

impl Shown {
    /// What is selected, unless the text is a secret.
    pub(crate) fn selection(&self) -> Option<crate::typing::Selection> {
        let caret = self.caret.index;
        let anchor = if caret == self.selected.start {
            self.selected.end
        } else {
            self.selected.start
        };
        (!self.secret).then_some(crate::typing::Selection { anchor, caret })
    }

    pub(crate) fn manner(&self) -> Manner {
        Manner {
            secret: self.secret,
            many_lines: self.many_lines,
            read_only: self.read_only,
            ..Manner::default()
        }
    }

    /// How long a row may get in a field with this much room. Nothing for a single line.
    pub(crate) fn longest_row(&self, room: f32) -> Option<f32> {
        let most = if self.long_lines { f32::MAX } else { room };
        self.many_lines.then_some(most)
    }
}

/// What came of the edits that were waiting.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Outcome {
    pub changed: bool,
    pub submitted: bool,
    pub copied: Option<String>,
    /// Whether the caret may stand somewhere else now, so it has to be shown.
    pub moved: bool,
}

/// Everything about a text field that lasts from frame to frame, except the text itself.
#[derive(Debug, Default)]
pub(crate) struct Editor {
    selection: Selection,
    /// What a held pointer selected first. Pulling never selects less than that.
    grabbed: Option<(Grain, Range<usize>)>,
    /// How far from the left edge the up and down keys try to stay.
    column: Option<f32>,
    composing: Option<Composing>,
    history: History<Selection>,
    /// The text as it was last seen, to notice when the app changes it.
    known: Rc<str>,
    waiting: Vec<Edit>,
    /// What the app wants to be selected.
    wanted: Option<crate::typing::Selection>,
    /// Whether the last thing that happened was a change by the user. If the app goes on from
    /// there, as with a second bracket, both are one step.
    just_changed: bool,
}

impl Editor {
    /// Keeps an edit until the app's code hands over the text.
    pub fn wait(&mut self, edit: Edit) {
        self.waiting.push(edit);
    }

    /// Lets go of the text, as when another field gets the keyboard.
    pub fn rest(&mut self) {
        self.composing = None;
        self.grabbed = None;
        self.history.pause();
    }

    pub fn is_held(&self) -> bool {
        self.grabbed.is_some()
    }

    pub fn let_go(&mut self) {
        self.grabbed = None;
    }

    /**
        Selects something for the app. It counts at once and again the next time, because the app
        may change the text right after this, and mean a place in the new one.
    */
    pub fn select(&mut self, part: crate::typing::Selection) {
        self.select_within(&self.known.clone(), part);
        self.wanted = Some(part);
    }

    /// What is selected. The anchor comes first.
    pub fn selection(&self) -> (usize, Caret) {
        (self.selection.anchor, self.selection.caret)
    }

    /// Does what has been waiting. `measure` tells where the letters of a text are.
    pub fn work(&mut self, text: &mut String, manner: Manner, measure: &mut Measure) -> Outcome {
        self.notice_changes(text, manner.undoable);
        let mut outcome = Outcome::default();
        if let Some(part) = self.wanted.take() {
            self.select_within(text, part);
            outcome.moved = true;
        }
        if self.waiting.is_empty() {
            return outcome;
        }
        let mut goes_back = false;
        for edit in std::mem::take(&mut self.waiting) {
            let edit = match edit {
                Edit::Cut if manner.read_only => Edit::Copy,
                edit if manner.read_only && edit.changes_text() => continue,
                edit => edit,
            };
            outcome.moved = true;
            goes_back = matches!(edit, Edit::Undo | Edit::Redo);
            if !matches!(edit, Edit::Compose(..)) {
                self.composing = None;
            }
            match edit {
                Edit::Copy | Edit::Cut if manner.secret || self.selection.range().is_empty() => {}
                Edit::Copy => outcome.copied = Some(self.selected(text).to_owned()),
                Edit::Cut => {
                    outcome.copied = Some(self.selected(text).to_owned());
                    self.insert(text, "", Kind::Single);
                }
                Edit::Submit { shift } if manner.many_lines && (shift || !manner.enter_sends) => {
                    self.history.pause();
                    self.insert(text, "\n", Kind::Typing);
                }
                Edit::Submit { .. } => outcome.submitted = true,
                edit => {
                    let reading = Reading::new(self.shared(text), manner, measure);
                    self.apply(edit, text, &reading);
                }
            }
        }
        let now = self.shared(text);
        outcome.changed = !Rc::ptr_eq(&now, &self.known);
        self.known = now;
        self.just_changed = outcome.changed && !goes_back;
        outcome
    }

    /// What to draw, after the work on a text.
    pub fn shown(&self, text: &str, manner: Manner) -> Shown {
        let selected = self.selection.range();
        if self.composing.is_none() && manner.many_lines && !manner.secret {
            // The common case makes no copy, because the text may be long.
            return Shown {
                many_lines: true,
                read_only: manner.read_only,
                text: self.known.clone(),
                selected,
                caret: self.selection.caret,
                ..Shown::default()
            };
        }
        let start = selected.start;
        let mut whole = text.to_owned();
        let secret = manner.secret;
        let (selected, caret, composing) = match &self.composing {
            None => (selected, self.selection.caret, 0..0),
            Some(composing) => {
                whole.insert_str(start, &composing.text);
                let at = start + composing.caret.unwrap_or(composing.text.len());
                let caret = Caret {
                    index: at,
                    after_letter: at > start,
                };
                (at..at, caret, start..start + composing.text.len())
            }
        };
        let shown = |index| reading::to_shown(&whole, index, secret);
        Shown {
            secret,
            many_lines: manner.many_lines,
            read_only: manner.read_only,
            selected: shown(selected.start)..shown(selected.end),
            caret: reading::shown_caret(&whole, caret, secret),
            composing: shown(composing.start)..shown(composing.end),
            text: if secret {
                reading::hide(&whole).into()
            } else if manner.many_lines {
                whole.as_str().into()
            } else {
                reading::flat(&whole).into()
            },
            ..Shown::default()
        }
    }

    fn apply(&mut self, edit: Edit, text: &mut String, reading: &Reading) {
        let Selection { anchor, caret } = self.selection;
        let clean = |text: &str| clean(text, reading.has_many_lines());
        let column = self.column.take();
        match edit {
            Edit::Type(typed) => self.type_in(text, &clean(&typed)),
            Edit::Paste(pasted) => self.insert(text, &clean(&pasted), Kind::Single),
            Edit::Compose(typed, caret) => self.compose(text, typed, caret),
            Edit::Replace(other) => {
                self.selection = Selection::over(0..text.len());
                self.insert(text, &clean(&other), Kind::Single);
            }
            Edit::Erase { forward, word } => {
                if anchor == caret.index {
                    self.selection.anchor = match (forward, word) {
                        (true, true) => reading.next_word(anchor),
                        (true, false) => reading.next(anchor),
                        (false, true) => reading.previous_word(anchor),
                        (false, false) => reading.previous(anchor),
                    };
                }
                self.insert(text, "", Kind::Deleting);
            }
            Edit::Go { to, select } => {
                self.history.pause();
                let caret = match to {
                    Goal::Up | Goal::Down => {
                        let x = column.unwrap_or_else(|| reading.x(caret));
                        self.column = Some(x);
                        reading.beside(caret, to == Goal::Down, x)
                    }
                    to => self.go(to, select, reading),
                };
                self.selection.caret = caret;
                if !select {
                    self.selection.anchor = caret.index;
                }
            }
            Edit::Press { at, grain, select } => self.press(at, grain, select, reading),
            Edit::Pull { at } => self.pull(at, reading),
            Edit::SelectAll => self.selection = Selection::over(0..text.len()),
            Edit::Select(part) => self.select_within(text, part),
            Edit::Indent { back } => self.indent(text, back),
            Edit::Deselect => self.selection = Selection::at(caret.index),
            Edit::Undo => {
                let now = self.moment(text);
                self.return_to(text, |history| history.undo(now));
            }
            Edit::Redo => {
                let now = self.moment(text);
                self.return_to(text, |history| history.redo(now));
            }
            // These need no letters, so they are done before anything is measured.
            Edit::Copy | Edit::Cut | Edit::Submit { .. } => {}
        }
    }

    fn select_within(&mut self, text: &str, part: crate::typing::Selection) {
        self.history.pause();
        let part = part.within(text);
        self.selection = Selection {
            anchor: part.anchor,
            ..Selection::over(part.anchor..part.caret)
        };
    }

    /// Moves lines to the right or back, or fills up to the next stop where the caret is.
    fn indent(&mut self, text: &mut String, back: bool) {
        let range = self.selection.range();
        if !back && !text[range.clone()].contains('\n') {
            self.type_in(text, &indent::up_to_next_stop(text, range.start));
            return;
        }
        let Some(indented) = Indented::new(text, range, back) else {
            return;
        };
        let selection = self.selection;
        self.history.pause();
        self.selection = Selection::over(indented.lines.clone());
        self.insert(text, &indented.text, Kind::Single);
        self.selection = Selection {
            anchor: indented.place(selection.anchor),
            caret: Caret {
                index: indented.place(selection.caret.index),
                ..selection.caret
            },
        };
    }

    fn go(&self, to: Goal, select: bool, reading: &Reading) -> Caret {
        let caret = self.selection.caret;
        let range = self.selection.range();
        let at = |index| Selection::at(index).caret;
        match to {
            // Without Shift, an arrow only leaves the selection, on the side it points to.
            Goal::Left | Goal::Right if !select && !range.is_empty() => {
                let anchor = at(self.selection.anchor);
                let caret_is_left = reading.is_before(caret, anchor);
                if caret_is_left == (to == Goal::Left) {
                    caret
                } else {
                    anchor
                }
            }
            Goal::Left => reading.left(caret),
            Goal::Right => reading.right(caret),
            Goal::PreviousWord => at(reading.previous_word(caret.index)),
            Goal::NextWord => at(reading.next_word(caret.index)),
            Goal::Up | Goal::Down => caret,
            Goal::RowStart => reading.ends(caret).0,
            Goal::RowEnd => reading.ends(caret).1,
            Goal::Start => at(0),
            Goal::End => Selection::over(0..reading.len()).caret,
        }
    }

    fn press(&mut self, at: Point, grain: Grain, select: bool, reading: &Reading) {
        self.history.pause();
        let caret = reading.caret_at(at);
        if select {
            self.selection.caret = caret;
            self.grabbed = Some((Grain::Letter, self.selection.anchor..self.selection.anchor));
            return;
        }
        let part = unit(at, grain, reading);
        self.selection = match grain {
            Grain::Letter => Selection {
                anchor: caret.index,
                caret,
            },
            Grain::Word | Grain::All => Selection::over(part.clone()),
        };
        self.grabbed = Some((grain, part));
    }

    fn pull(&mut self, at: Point, reading: &Reading) {
        let Some((grain, first)) = self.grabbed.clone() else {
            return;
        };
        let part = unit(at, grain, reading);
        self.selection = if grain == Grain::Letter {
            Selection {
                anchor: first.start,
                caret: reading.caret_at(at),
            }
        } else if part.start < first.start {
            Selection {
                anchor: first.end,
                caret: Selection::at(part.start).caret,
            }
        } else {
            Selection::over(first.start..part.end.max(first.end))
        };
    }

    fn type_in(&mut self, text: &mut String, typed: &str) {
        let before = text[..self.selection.range().start].chars().next_back();
        let new_word =
            before.is_some_and(char::is_whitespace) && !typed.starts_with(char::is_whitespace);
        if new_word || !self.selection.range().is_empty() {
            self.history.pause();
        }
        self.insert(text, typed, Kind::Typing);
    }

    fn compose(&mut self, text: &mut String, typed: Rc<str>, caret: Option<usize>) {
        if typed.is_empty() {
            self.composing = None;
            return;
        }
        if !self.selection.range().is_empty() {
            self.insert(text, "", Kind::Single);
        }
        let caret = caret.filter(|&caret| typed.is_char_boundary(caret));
        self.composing = Some(Composing { text: typed, caret });
    }

    /// Puts letters in place of the selection.
    fn insert(&mut self, text: &mut String, new: &str, kind: Kind) {
        let range = self.selection.range();
        if range.is_empty() && new.is_empty() {
            return;
        }
        let (known, selection) = (&self.known, self.selection);
        self.history.record(kind, || Moment {
            text: shared(known, text),
            selection,
        });
        text.replace_range(range.clone(), new);
        let end = range.start + new.len();
        self.selection = Selection::at(end);
        self.selection.caret.after_letter = !new.is_empty();
    }

    fn return_to(
        &mut self,
        text: &mut String,
        step: impl FnOnce(&mut History<Selection>) -> Option<Moment<Selection>>,
    ) {
        if let Some(moment) = step(&mut self.history) {
            text.clear();
            text.push_str(&moment.text);
            self.selection = moment.selection;
        }
    }

    fn selected<'t>(&self, text: &'t str) -> &'t str {
        &text[self.selection.range()]
    }

    /// Keeps the selection inside the text when the app put another one there.
    fn notice_changes(&mut self, text: &str, undoable: bool) {
        let just_changed = std::mem::take(&mut self.just_changed);
        if *text == *self.known {
            return;
        }
        if undoable {
            self.go_along(text, just_changed);
            return;
        }
        let was_at_end = self.selection.caret.index == self.known.len();
        self.history = History::default();
        self.selection = if was_at_end {
            Selection::at(text.len())
        } else {
            Selection {
                anchor: text.floor_char_boundary(self.selection.anchor),
                caret: Caret {
                    index: text.floor_char_boundary(self.selection.caret.index),
                    ..self.selection.caret
                },
            }
        };
        self.known = text.into();
    }

    /// Takes a change by the app in as a step that can be undone, or as a part of the last one.
    fn go_along(&mut self, text: &str, belongs_to_last: bool) {
        let known = std::mem::replace(&mut self.known, text.into());
        let (head, tail) = exactly_shared_ends(&known, text);
        if !belongs_to_last {
            let selection = self.selection;
            self.history.record(Kind::Single, || Moment {
                text: known.clone(),
                selection,
            });
        }
        self.history.pause();
        // Places around the change stay with the letters beside them.
        let moved = |index: usize| {
            if index <= head {
                index
            } else if index >= known.len() - tail {
                index + text.len() - known.len()
            } else {
                text.len() - tail
            }
        };
        self.selection.anchor = moved(self.selection.anchor);
        self.selection.caret.index = moved(self.selection.caret.index);
    }

    fn moment(&self, text: &str) -> Moment<Selection> {
        Moment {
            text: self.shared(text),
            selection: self.selection,
        }
    }

    fn shared(&self, text: &str) -> Rc<str> {
        shared(&self.known, text)
    }
}

/// The known copy of a text if it is still the same, so a long one isn't copied again and again.
fn shared(known: &Rc<str>, text: &str) -> Rc<str> {
    if **known == *text {
        known.clone()
    } else {
        text.into()
    }
}

/// What a click at a point selects.
fn unit(at: Point, grain: Grain, reading: &Reading) -> Range<usize> {
    match grain {
        Grain::Letter => {
            let index = reading.caret_at(at).index;
            index..index
        }
        Grain::Word => reading.word_at(at),
        Grain::All => reading.whole_at(at),
    }
}

/// Text as a field takes it: signs without a shape go, and in a single line, line breaks too.
fn clean(text: &str, many_lines: bool) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let text = if many_lines {
        text.replace('\t', TAB)
    } else {
        text.trim_end_matches('\n').replace(['\n', '\t'], " ")
    };
    text.chars()
        .filter(|&letter| letter == '\n' || !letter.is_control())
        .collect()
}

#[cfg(test)]
mod tests;
