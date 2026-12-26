//! Where all the lines of a text are, so a caret can go from one to another.

use std::ops::Range;
use std::rc::Rc;

use super::{Caret, TextLine};
use crate::geometry::{Area, Point};

/// One line as the user sees it. A long paragraph has several.
#[derive(Clone, Debug)]
pub(crate) struct Row {
    /// Where its paragraph starts in the text. The letters count from there.
    paragraph: usize,
    /// The lines of the paragraph, and which of them this is.
    lines: Rc<Vec<TextLine>>,
    line: usize,
    /// The part of the text that is on it.
    pub bytes: Range<usize>,
    /// Its upper edge, in logical pixels from the top of the text.
    pub top: f32,
    /// How high it is.
    pub height: f32,
}

impl Row {
    fn line(&self) -> &TextLine {
        &self.lines[self.line]
    }

    fn inside(&self, caret: Caret) -> Caret {
        Caret {
            index: caret.index - self.paragraph,
            ..caret
        }
    }

    fn outside(&self, caret: Caret) -> Caret {
        Caret {
            index: caret.index + self.paragraph,
            ..caret
        }
    }

    fn caret_at(&self, x: f32) -> Caret {
        self.outside(self.line().caret_at(x))
    }

    pub fn x(&self, caret: Caret) -> f32 {
        self.line().x(self.inside(caret))
    }

    /// The stretches of the row that a part of the text covers.
    pub fn stretches(&self, part: &Range<usize>) -> Vec<(f32, f32)> {
        let start = part.start.max(self.bytes.start);
        let end = part.end.min(self.bytes.end);
        if start >= end {
            return Vec::new();
        }
        let part = start - self.paragraph..end - self.paragraph;
        self.line().stretches(&part)
    }

    pub fn width(&self) -> f32 {
        self.line().width()
    }

    fn first(&self) -> Caret {
        Caret {
            index: self.bytes.start,
            after_letter: false,
        }
    }

    fn last(&self) -> Caret {
        Caret {
            index: self.bytes.end,
            after_letter: !self.bytes.is_empty(),
        }
    }

    /// The rest of its paragraph up to here, where words are looked for.
    fn paragraph_text<'t>(&self, text: &'t str) -> &'t str {
        &text[self.paragraph..self.bytes.end]
    }
}

/// A text in rows. There is always at least one.
#[derive(Clone, Debug)]
pub(crate) struct Page {
    pub rows: Vec<Row>,
}

/// Finds the lines of one paragraph.
pub(crate) type Measure<'a> = dyn FnMut(&str) -> Rc<Vec<TextLine>> + 'a;

impl Page {
    /// Puts a text in rows. Only line breaks start a new paragraph, and only if `breaks` is set.
    pub fn new(text: &str, breaks: bool, measure: &mut Measure) -> Self {
        let mut page = Self { rows: Vec::new() };
        let mut start = 0;
        let mut top = 0.0;
        let mut empty_height = None;
        loop {
            let rest = &text[start..];
            let end = rest
                .find('\n')
                .filter(|_| breaks)
                .map_or(text.len(), |length| start + length);
            // Line breaks from the app show as spaces. All of them are one byte long, so every
            // place stays the same.
            let words = text[start..end].replace(['\n', '\r'], " ");
            let mut lines = measure(&words);
            if lines.is_empty() {
                lines = Rc::new(vec![TextLine::default()]);
            }
            for (line, shown) in lines.iter().enumerate() {
                let from = shown.clusters.iter().map(|letter| letter.bytes.start).min();
                let height = if shown.height > 0.0 {
                    shown.height
                } else {
                    // An empty line is as high as one with a letter on it.
                    *empty_height
                        .get_or_insert_with(|| measure("X").first().map_or(0.0, |line| line.height))
                };
                page.rows.push(Row {
                    paragraph: start,
                    lines: lines.clone(),
                    line,
                    bytes: start + from.unwrap_or(shown.len())..start + shown.len(),
                    top,
                    height,
                });
                top += height;
            }
            if end == text.len() {
                return page;
            }
            start = end + 1;
        }
    }

    /// How much of the first row fits in a width, in bytes from its start.
    pub fn fitting(&self, width: f32) -> usize {
        let mut letters: Vec<_> = self.rows[0].line().clusters.iter().collect();
        letters.sort_by_key(|letter| letter.bytes.start);
        let mut taken = 0.0;
        let fits = letters.into_iter().take_while(|letter| {
            taken += letter.width;
            taken <= width
        });
        fits.last().map_or(0, |letter| letter.bytes.end)
    }

    pub fn width(&self) -> f32 {
        self.rows.iter().map(Row::width).fold(0.0, f32::max)
    }

    pub fn height(&self) -> f32 {
        self.rows.last().map_or(0.0, |row| row.top + row.height)
    }

    /// The row a caret stands on.
    pub fn row(&self, caret: Caret) -> &Row {
        &self.rows[self.row_number(caret)]
    }

    /// Where a caret stands: the line it fills has no width of its own.
    pub fn caret_area(&self, caret: Caret) -> Area {
        let row = self.row(caret);
        Area::new(row.x(caret), row.top, 0.0, row.height)
    }

    /// The caret closest to a point.
    pub fn caret_at(&self, point: Point) -> Caret {
        self.rows[self.row_at(point.y)].caret_at(point.x)
    }

    /// One letter to the left, as the user sees it.
    pub fn left(&self, caret: Caret) -> Caret {
        self.sideways(caret, true)
    }

    /// One letter to the right, as the user sees it.
    pub fn right(&self, caret: Caret) -> Caret {
        self.sideways(caret, false)
    }

    /// The caret above or below another one, as close to `x` as possible.
    pub fn beside(&self, caret: Caret, down: bool, x: f32) -> Caret {
        let row = self.row_number(caret);
        let next = if down {
            Some(row + 1).filter(|&row| row < self.rows.len())
        } else {
            row.checked_sub(1)
        };
        match (next, down) {
            (Some(row), _) => self.rows[row].caret_at(x),
            (None, true) => self.rows[row].last(),
            (None, false) => self.rows[row].first(),
        }
    }

    /// Where the caret's row starts and ends.
    pub fn ends(&self, caret: Caret) -> (Caret, Caret) {
        let row = self.row(caret);
        (row.first(), row.last())
    }

    /// Where the letter before a place in the text starts.
    pub fn previous(&self, index: usize) -> usize {
        let row = self.row_before(index);
        if index == row.paragraph {
            return index.saturating_sub(1);
        }
        row.paragraph + row.line().previous(index - row.paragraph)
    }

    /// Where the letter after a place in the text ends.
    pub fn next(&self, index: usize) -> usize {
        let row = self.row_after(index);
        if index == row.bytes.end {
            return self.after_break(index);
        }
        row.paragraph + row.line().next(index - row.paragraph)
    }

    /// Where the word before a place in the text starts.
    pub fn previous_word(&self, text: &str, index: usize) -> usize {
        let row = self.row_before(index);
        if index == row.paragraph {
            return index.saturating_sub(1);
        }
        let words = row.paragraph_text(text);
        let found = row.line().previous_word(words, index - row.paragraph);
        (row.paragraph + found).max(row.bytes.start)
    }

    /// Where the next word after a place in the text starts, or the end of the row.
    pub fn next_word(&self, text: &str, index: usize) -> usize {
        let row = self.row_after(index);
        if index == row.bytes.end {
            return self.after_break(index);
        }
        let words = row.paragraph_text(text);
        row.paragraph + row.line().next_word(words, index - row.paragraph)
    }

    /// The word, space or sign under a point.
    pub fn word_at(&self, point: Point) -> Range<usize> {
        let row = &self.rows[self.row_at(point.y)];
        let clusters = &row.line().clusters;
        let under = clusters
            .iter()
            .find(|cluster| point.x < cluster.x + cluster.width);
        let index = under.map_or(row.line().len(), |cluster| cluster.bytes.start);
        let word = row.line().word_around(index);
        (row.paragraph + word.start).max(row.bytes.start)..row.paragraph + word.end
    }

    /// The whole paragraph under a point.
    pub fn paragraph_at(&self, point: Point) -> Range<usize> {
        let start = self.rows[self.row_at(point.y)].paragraph;
        let end = self.rows.iter().filter(|row| row.paragraph == start);
        start..end.map(|row| row.bytes.end).max().unwrap_or(start)
    }

    fn row_at(&self, y: f32) -> usize {
        let after = self.rows.partition_point(|row| row.top <= y);
        after.saturating_sub(1)
    }

    /// Between two rows of a paragraph, the caret belongs to the one its letter is on.
    fn row_number(&self, caret: Caret) -> usize {
        let last = self.rows.len() - 1;
        if caret.after_letter {
            let first = self.rows.partition_point(|row| row.bytes.end < caret.index);
            return first.min(last);
        }
        let after = self
            .rows
            .partition_point(|row| row.bytes.start <= caret.index);
        after.saturating_sub(1)
    }

    fn row_before(&self, index: usize) -> &Row {
        self.row(Caret {
            index,
            after_letter: true,
        })
    }

    fn row_after(&self, index: usize) -> &Row {
        self.row(Caret {
            index,
            after_letter: false,
        })
    }

    /// The place after a line break, if there is one at this place.
    fn after_break(&self, index: usize) -> usize {
        let end = self.rows.last().map_or(0, |row| row.bytes.end);
        (index + 1).min(end)
    }

    fn sideways(&self, caret: Caret, to_left: bool) -> Caret {
        let step = |line: &TextLine, caret| {
            if to_left {
                line.left(caret)
            } else {
                line.right(caret)
            }
        };
        let number = self.row_number(caret);
        let row = &self.rows[number];
        let inside = row.inside(caret);
        let next = step(row.line(), inside);
        if next != inside {
            return row.outside(next);
        }
        // At an edge of the row, it goes on wherever the text does.
        let goes_back = if row.bytes.is_empty() {
            to_left
        } else {
            caret.index == row.bytes.start
        };
        if goes_back {
            let Some(row) = number.checked_sub(1).map(|number| &self.rows[number]) else {
                return caret;
            };
            let end = row.last();
            let is_same_place = end.index == caret.index;
            return if is_same_place {
                row.outside(step(row.line(), row.inside(end)))
            } else {
                end
            };
        }
        let Some(row) = self.rows.get(number + 1) else {
            return caret;
        };
        let start = row.first();
        if start.index == caret.index {
            row.outside(step(row.line(), row.inside(start)))
        } else {
            start
        }
    }
}
