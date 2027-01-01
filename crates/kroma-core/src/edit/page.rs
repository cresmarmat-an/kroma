//! Where all the lines of a text are, so a caret can go from one to another.

use std::ops::Range;
use std::rc::Rc;

use super::compare::shared_ends;
use super::reading::flat;
use super::{Caret, TextLine};
use crate::geometry::{Area, Point};

/// One line as the user sees it. A long paragraph has several.
#[derive(Clone, Debug)]
pub(crate) struct Row {
    /// Where its paragraph starts in the text. The letters count from there.
    paragraph: usize,
    /// How many paragraphs come before that one.
    pub number: usize,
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

    /// How far below the top edge its letters stand.
    pub fn baseline(&self) -> f32 {
        self.line().baseline
    }

    /// Whether it is the first one of its paragraph.
    pub fn starts_line(&self) -> bool {
        self.line == 0
    }

    /// The part of the text that its paragraph covers.
    pub fn paragraph(&self) -> Range<usize> {
        let end = self.lines.last().map_or(0, TextLine::len);
        self.paragraph..self.paragraph + end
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

/// A part of a row, in logical pixels from the top left corner of the text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stretch {
    pub area: Area,
    /// The line its letters stand on.
    pub baseline: f32,
}

/// A text in rows. There is always at least one.
#[derive(Clone, Debug, Default)]
pub(crate) struct Page {
    pub rows: Vec<Row>,
    width: f32,
    height: f32,
}

/// Finds the lines of one paragraph, and gets told where in the text it is.
pub(crate) type Measure<'a> = dyn FnMut(&str, Range<usize>) -> Rc<Vec<TextLine>> + 'a;

impl Page {
    /// Puts a text in rows. Only line breaks start a new paragraph, and only if `breaks` is set.
    pub fn new(text: &str, breaks: bool, measure: &mut Measure) -> Self {
        let mut page = Self::default();
        page.measure(text, 0..text.len(), breaks, measure);
        page
    }

    /**
        Puts a changed text in rows. Paragraphs before and after the change are taken over from
        the page of the older text, so typing in a long text costs little more than in a short one.
    */
    pub fn changed(&self, older: &str, text: &str, measure: &mut Measure) -> Self {
        let (from, tail) = unchanged(older, text);
        let mut page = Self::default();
        page.rows.reserve(self.rows.len());
        let kept = self.rows.partition_point(|row| row.paragraph < from);
        for row in &self.rows[..kept] {
            page.add(row.clone());
        }
        let Some(tail) = tail else {
            page.measure(text, from..text.len(), true, measure);
            return page;
        };
        // The line break before the tail belongs to the changed part.
        let end = text.len() - tail;
        page.measure(text, from..end - 1, true, measure);
        let old_end = older.len() - tail;
        let kept = self.rows.partition_point(|row| row.paragraph < old_end);
        for row in &self.rows[kept..] {
            let place = |old: usize| old - old_end + end;
            page.add(Row {
                paragraph: place(row.paragraph),
                bytes: place(row.bytes.start)..place(row.bytes.end),
                ..row.clone()
            });
        }
        page
    }

    fn add(&mut self, row: Row) {
        self.width = self.width.max(row.width());
        let top = self.height;
        self.height += row.height;
        let number = self.rows.last().map_or(0, |last| {
            last.number + usize::from(last.paragraph != row.paragraph)
        });
        self.rows.push(Row { top, number, ..row });
    }

    /// Adds the rows of the paragraphs in a part of the text.
    fn measure(&mut self, text: &str, part: Range<usize>, breaks: bool, measure: &mut Measure) {
        let mut start = part.start;
        loop {
            let rest = &text[start..part.end];
            let end = rest
                .find('\n')
                .filter(|_| breaks)
                .map_or(part.end, |length| start + length);
            // Line breaks from the app show as spaces. All of them are one byte long, so every
            // place stays the same.
            let mut lines = measure(&flat(&text[start..end]), start..end);
            if lines.is_empty() {
                lines = Rc::new(vec![TextLine::default()]);
            }
            for (line, shown) in lines.iter().enumerate() {
                let from = shown.clusters.iter().map(|letter| letter.bytes.start).min();
                let height = if start < end {
                    shown.height
                } else {
                    // An empty line is as high as one with a letter on it.
                    let lines = measure("X", start..start);
                    lines.first().map_or(0.0, |line| line.height)
                };
                self.add(Row {
                    paragraph: start,
                    number: 0,
                    lines: lines.clone(),
                    line,
                    bytes: start + from.unwrap_or(shown.len())..start + shown.len(),
                    top: 0.0,
                    height,
                });
            }
            if end == part.end {
                return;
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
        self.width
    }

    pub fn height(&self) -> f32 {
        self.height
    }

    /// The rows that show between two heights.
    pub fn rows_between(&self, from: f32, to: f32) -> &[Row] {
        let first = self.rows.partition_point(|row| row.top + row.height < from);
        let end = self.rows.partition_point(|row| row.top <= to);
        &self.rows[first..end.max(first)]
    }

    /// Where a part of the text shows, row by row.
    pub fn stretches(&self, part: &Range<usize>) -> Vec<Stretch> {
        let first = self.rows.partition_point(|row| row.bytes.end < part.start);
        let rows = self.rows[first..]
            .iter()
            .take_while(|row| row.bytes.start <= part.end);
        rows.flat_map(|row| {
            row.stretches(part).into_iter().map(|(from, to)| Stretch {
                area: Area::new(from, row.top, to - from, row.height),
                baseline: row.top + row.baseline(),
            })
        })
        .collect()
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

/**
    What two texts have in common, in whole paragraphs: where the first paragraph that differs
    starts, and how long the part after the last one is, if there is a line break before it.
*/
fn unchanged(older: &str, text: &str) -> (usize, Option<usize>) {
    let (head, tail) = shared_ends(older, text);
    let other = text.as_bytes();
    let from = other[..head]
        .iter()
        .rposition(|&byte| byte == b'\n')
        .map_or(0, |at| at + 1);
    let last = &other[other.len() - tail..];
    let line_break = last.iter().position(|&byte| byte == b'\n');
    (from, line_break.map(|at| tail - at - 1))
}

#[cfg(test)]
mod tests {
    use super::super::line::tests::line;
    use super::*;

    /// Everything that can be asked about the rows of a page.
    fn described(page: &Page) -> Vec<String> {
        let rows = page.rows.iter();
        rows.map(|row| {
            format!(
                "{} {} {:?} {} {} {}",
                row.number,
                row.paragraph,
                row.bytes,
                row.top,
                row.height,
                row.width()
            )
        })
        .chain([format!("{} {}", page.width(), page.height())])
        .collect()
    }

    #[test]
    fn a_changed_text_gets_the_same_page_as_a_new_one() {
        let long: String = (0..60).map(|at| format!("line {at} é\n")).collect();
        let changes: [(Range<usize>, &str); 9] = [
            (0..0, "x"),
            (300..300, "\n"),
            (300..300, "\n\n\nmany\n"),
            (200..330, ""),
            (250..252, "a much longer piece than before"),
            (long.len()..long.len(), "end"),
            (long.len() - 1..long.len(), ""),
            (0..long.len(), ""),
            (0..long.len(), "other"),
        ];
        let mut asked = 0;
        for (part, new) in changes {
            let part = long.floor_char_boundary(part.start)..long.floor_char_boundary(part.end);
            let mut text = long.clone();
            text.replace_range(part, new);
            for (older, text) in [(&long, &text), (&text, &long)] {
                let mut measure = |words: &str, _: Range<usize>| Rc::new(vec![line(words)]);
                let page = Page::new(older, true, &mut measure);
                let mut counted = |words: &str, _: Range<usize>| {
                    asked += 1;
                    Rc::new(vec![line(words)])
                };
                let changed = page.changed(older, text, &mut counted);
                let fresh = Page::new(text, true, &mut measure);
                assert_eq!(described(&changed), described(&fresh), "{new:?}");
            }
        }
        assert!(asked < 400, "only what changed is measured, not {asked}");
    }
}
