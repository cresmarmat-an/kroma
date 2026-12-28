//! What the keyboard does to a control that takes in its own typing.

use std::ops::Range;
use std::rc::Rc;

use crate::input::{Held, Key};

/// Something the user typed into a control that an app makes up itself.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Typing {
    /// Letters to put in place of the selection, or at the caret. This is never empty.
    Text(Rc<str>),
    /**
        Letters that the keyboard may still turn into others, as when writing Chinese, and where
        its own caret is among them, counted in bytes. Show them at the caret, but don't put them
        into the text. Each one takes the place of the last, and an empty one ends it.
    */
    Composing(Rc<str>, Option<usize>),
    /// Text from the clipboard, which may have many lines.
    Pasted(Rc<str>),
    /// A key that types no letter, and what is held with it. A held key comes again and again.
    Key(Key, Held),
    /// The keys that select everything.
    SelectAll,
    /// The keys that copy.
    Copy,
    /// The keys that copy and take away.
    Cut,
    /// The keys that take back the last change.
    Undo,
    /// The keys that make a change again that was taken back.
    Redo,
    /// A screen reader moved the caret, or selected something.
    Select(Selection),
}

/**
    A part of a text that is selected. Both ends are counted in bytes from the start of the text,
    as Rust does it. With nothing selected they are the same, and that is where the caret is.
*/
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct Selection {
    /// The end that stays when the other one moves.
    pub anchor: usize,
    /// The end that moves, where the caret is.
    pub caret: usize,
}

impl Selection {
    /// Selects nothing, and puts the caret at a place.
    pub const fn at(caret: usize) -> Self {
        Self {
            anchor: caret,
            caret,
        }
    }

    /// What is selected, from its start to its end.
    pub fn range(self) -> Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }

    /// Whether nothing is selected, so there is only a caret.
    pub fn is_empty(self) -> bool {
        self.anchor == self.caret
    }

    /// The same, but never past the end of a text or inside one of its letters.
    pub(crate) fn within(self, text: &str) -> Self {
        Self {
            anchor: text.floor_char_boundary(self.anchor),
            caret: text.floor_char_boundary(self.caret),
        }
    }
}

/// Selects a part of a text, with the caret at its end.
impl From<Range<usize>> for Selection {
    fn from(part: Range<usize>) -> Self {
        Self {
            anchor: part.start,
            caret: part.end,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_selection_stays_inside_the_text_and_on_whole_letters() {
        let text = "añb";
        assert_eq!(Selection::at(9).within(text), Selection::at(4));
        assert_eq!(Selection::at(2).within(text), Selection::at(1));
        let backwards = Selection {
            anchor: 3,
            caret: 1,
        };
        assert_eq!(backwards.range(), 1..3);
        assert_eq!(Selection::from(1..3).caret, 3);
    }
}
