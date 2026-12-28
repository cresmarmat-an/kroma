//! A text together with where its letters are. A secret text is measured as dots.

use std::ops::Range;
use std::rc::Rc;

use super::{Caret, DOT, Manner, Page};
use crate::geometry::Point;

/// Finds out where the letters of a text are.
pub(super) type Measure<'a> = dyn FnMut(Rc<str>) -> Rc<Page> + 'a;

pub(super) struct Reading {
    text: Rc<str>,
    manner: Manner,
    page: Rc<Page>,
}

impl Reading {
    pub fn new(text: Rc<str>, manner: Manner, measure: &mut Measure) -> Self {
        let page = if manner.secret {
            measure(hide(&text).into())
        } else {
            measure(text.clone())
        };
        Self { text, manner, page }
    }

    pub fn has_many_lines(&self) -> bool {
        self.manner.many_lines
    }

    pub fn len(&self) -> usize {
        self.text.len()
    }

    /// Whether one place comes before another, as the user sees it.
    pub fn is_before(&self, one: Caret, other: Caret) -> bool {
        let place = |caret| {
            let area = self.page.caret_area(self.shown_caret(caret));
            (area.y, area.x)
        };
        place(one) < place(other)
    }

    /// How far from the left edge a caret stands.
    pub fn x(&self, caret: Caret) -> f32 {
        self.page.caret_area(self.shown_caret(caret)).x
    }

    pub fn caret_at(&self, point: Point) -> Caret {
        self.real_caret(self.page.caret_at(point))
    }

    pub fn left(&self, caret: Caret) -> Caret {
        self.real_caret(self.page.left(self.shown_caret(caret)))
    }

    pub fn right(&self, caret: Caret) -> Caret {
        self.real_caret(self.page.right(self.shown_caret(caret)))
    }

    /// The caret on the row above or below.
    pub fn beside(&self, caret: Caret, down: bool, x: f32) -> Caret {
        self.real_caret(self.page.beside(self.shown_caret(caret), down, x))
    }

    /// Where the row of a caret starts and ends.
    pub fn ends(&self, caret: Caret) -> (Caret, Caret) {
        let (start, end) = self.page.ends(self.shown_caret(caret));
        (self.real_caret(start), self.real_caret(end))
    }

    pub fn previous(&self, index: usize) -> usize {
        self.real(self.page.previous(self.shown(index)))
    }

    pub fn next(&self, index: usize) -> usize {
        self.real(self.page.next(self.shown(index)))
    }

    /// In a secret text, words stay hidden too, so all of it counts as one.
    pub fn previous_word(&self, index: usize) -> usize {
        if self.manner.secret {
            0
        } else {
            self.page.previous_word(&self.text, index)
        }
    }

    pub fn next_word(&self, index: usize) -> usize {
        if self.manner.secret {
            self.len()
        } else {
            self.page.next_word(&self.text, index)
        }
    }

    /// The word under a point.
    pub fn word_at(&self, point: Point) -> Range<usize> {
        if self.manner.secret {
            return 0..self.len();
        }
        self.page.word_at(point)
    }

    /// Everything that three clicks select.
    pub fn whole_at(&self, point: Point) -> Range<usize> {
        if self.manner.many_lines {
            self.page.paragraph_at(point)
        } else {
            0..self.len()
        }
    }

    fn shown_caret(&self, caret: Caret) -> Caret {
        shown_caret(&self.text, caret, self.manner.secret)
    }

    fn shown(&self, index: usize) -> usize {
        to_shown(&self.text, index, self.manner.secret)
    }

    fn real(&self, index: usize) -> usize {
        if !self.manner.secret {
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
