//! A text together with where its letters are. A secret text is measured as dots.

use std::ops::Range;
use std::rc::Rc;

use super::{Caret, DOT, TextLine};

pub(super) struct Reading {
    text: String,
    secret: bool,
    line: Rc<TextLine>,
}

impl Reading {
    pub fn new(text: &str, secret: bool, measure: &mut dyn FnMut(&str) -> Rc<TextLine>) -> Self {
        let line = if secret {
            measure(&hide(text))
        } else {
            measure(&flat(text))
        };
        Self {
            text: text.to_owned(),
            secret,
            line,
        }
    }

    pub fn len(&self) -> usize {
        self.text.len()
    }

    pub fn x(&self, caret: Caret) -> f32 {
        self.line.x(shown_caret(&self.text, caret, self.secret))
    }

    pub fn caret_at(&self, x: f32) -> Caret {
        self.real_caret(self.line.caret_at(x))
    }

    pub fn left(&self, caret: Caret) -> Caret {
        self.real_caret(self.line.left(shown_caret(&self.text, caret, self.secret)))
    }

    pub fn right(&self, caret: Caret) -> Caret {
        self.real_caret(self.line.right(shown_caret(&self.text, caret, self.secret)))
    }

    pub fn previous(&self, index: usize) -> usize {
        self.real(self.line.previous(self.shown(index)))
    }

    pub fn next(&self, index: usize) -> usize {
        self.real(self.line.next(self.shown(index)))
    }

    /// In a secret text, words stay hidden too, so all of it counts as one.
    pub fn previous_word(&self, index: usize) -> usize {
        if self.secret {
            0
        } else {
            self.line.previous_word(&self.text, index)
        }
    }

    pub fn next_word(&self, index: usize) -> usize {
        if self.secret {
            self.len()
        } else {
            self.line.next_word(&self.text, index)
        }
    }

    /// The word under a place on the line.
    pub fn word_at(&self, x: f32) -> Range<usize> {
        if self.secret {
            return 0..self.len();
        }
        let clusters = &self.line.clusters;
        let under = clusters
            .iter()
            .find(|cluster| x < cluster.x + cluster.width);
        self.line
            .word_around(under.map_or(self.len(), |cluster| cluster.bytes.start))
    }

    fn shown(&self, index: usize) -> usize {
        to_shown(&self.text, index, self.secret)
    }

    fn real(&self, index: usize) -> usize {
        if !self.secret {
            return index;
        }
        let mut starts = self.text.char_indices().map(|(start, _)| start);
        starts.nth(index / DOT.len_utf8()).unwrap_or(self.len())
    }

    fn real_caret(&self, caret: Caret) -> Caret {
        Caret {
            index: self.real(caret.index),
            ..caret
        }
    }
}

/// Line breaks from the app show as spaces. Both are one byte long, so every place stays the same.
pub(super) fn flat(text: &str) -> String {
    text.replace(['\n', '\r'], " ")
}

/// One dot for each letter.
pub(super) fn hide(text: &str) -> String {
    text.chars().map(|_| DOT).collect()
}

/// Where a place in the text is among the dots.
pub(super) fn to_shown(text: &str, index: usize, secret: bool) -> usize {
    if secret {
        text[..index].chars().count() * DOT.len_utf8()
    } else {
        index
    }
}

pub(super) fn shown_caret(text: &str, caret: Caret, secret: bool) -> Caret {
    Caret {
        index: to_shown(text, caret.index, secret),
        ..caret
    }
}
