//! Where the letters of one line are, so a caret can move between them.

use std::ops::Range;

/// Letters that belong together, such as an "e" and its accent. A caret never goes between them.
#[derive(Clone, Debug, PartialEq)]
pub struct Cluster {
    /// The part of the text.
    pub bytes: Range<usize>,
    /// The left edge, in logical pixels from the start of the line.
    pub x: f32,
    /// Width in logical pixels.
    pub width: f32,
    /// Whether it is read from right to left.
    pub backwards: bool,
    /// Whether a word, a space or a sign starts here.
    pub starts_word: bool,
}

/// One line of text, letter by letter.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextLine {
    /// The letters from left to right, which isn't always the order they are read in.
    pub clusters: Vec<Cluster>,
    /// Height in logical pixels.
    pub height: f32,
    /// How far below the top edge the letters stand.
    pub baseline: f32,
}

/// A place between two letters.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Caret {
    /// How many bytes of the text come before it.
    pub index: usize,
    /**
        Whether it belongs to the letter before it. That only matters where text changes its
        direction, because the two letters aren't side by side there.
    */
    pub after_letter: bool,
}

impl Caret {
    fn before(cluster: &Cluster) -> Self {
        Self {
            index: cluster.bytes.start,
            after_letter: false,
        }
    }

    fn after(cluster: &Cluster) -> Self {
        Self {
            index: cluster.bytes.end,
            after_letter: true,
        }
    }
}

impl TextLine {
    /// The length of the text in bytes.
    pub fn len(&self) -> usize {
        let ends = self.clusters.iter().map(|cluster| cluster.bytes.end);
        ends.max().unwrap_or(0)
    }

    /// Whether there is no text.
    pub fn is_empty(&self) -> bool {
        self.clusters.is_empty()
    }

    /// Width in logical pixels.
    pub fn width(&self) -> f32 {
        self.clusters
            .last()
            .map_or(0.0, |cluster| cluster.x + cluster.width)
    }

    /// Where a caret stands, in logical pixels from the start of the line.
    pub fn x(&self, caret: Caret) -> f32 {
        let place = self.place(caret);
        match place.checked_sub(1) {
            Some(left) => self.clusters[left].x + self.clusters[left].width,
            None => self.clusters.first().map_or(0.0, |cluster| cluster.x),
        }
    }

    /// The caret closest to a place on the line.
    pub fn caret_at(&self, x: f32) -> Caret {
        let Some(cluster) = self
            .clusters
            .iter()
            .find(|cluster| x < cluster.x + cluster.width)
            .or(self.clusters.last())
        else {
            return Caret::default();
        };
        let left_half = x < cluster.x + cluster.width / 2.0;
        if left_half == cluster.backwards {
            Caret::after(cluster)
        } else {
            Caret::before(cluster)
        }
    }

    /// One letter to the left, as the user sees it.
    pub fn left(&self, caret: Caret) -> Caret {
        match self.place(caret).checked_sub(1) {
            Some(crossed) if self.clusters[crossed].backwards => {
                Caret::after(&self.clusters[crossed])
            }
            Some(crossed) => Caret::before(&self.clusters[crossed]),
            None => caret,
        }
    }

    /// One letter to the right, as the user sees it.
    pub fn right(&self, caret: Caret) -> Caret {
        match self.clusters.get(self.place(caret)) {
            Some(crossed) if crossed.backwards => Caret::before(crossed),
            Some(crossed) => Caret::after(crossed),
            None => caret,
        }
    }

    /// Where the letter before a place in the text starts.
    pub fn previous(&self, index: usize) -> usize {
        self.last_start(|cluster| cluster.bytes.start < index)
    }

    /// Where the letter after a place in the text ends.
    pub fn next(&self, index: usize) -> usize {
        let ends = self.clusters.iter().map(|cluster| cluster.bytes.end);
        ends.filter(|&end| end > index).min().unwrap_or(index)
    }

    /// Where the word before a place in the text starts.
    pub fn previous_word(&self, text: &str, index: usize) -> usize {
        self.last_start(|cluster| cluster.bytes.start < index && self.is_word(text, cluster))
    }

    /// Where the next word after a place in the text starts, or the end of the text.
    pub fn next_word(&self, text: &str, index: usize) -> usize {
        self.clusters
            .iter()
            .filter(|cluster| cluster.bytes.start > index && self.is_word(text, cluster))
            .map(|cluster| cluster.bytes.start)
            .min()
            .unwrap_or(self.len())
    }

    /// The word, space or sign that a place in the text belongs to.
    pub fn word_around(&self, index: usize) -> Range<usize> {
        let index = index.min(self.previous(self.len()));
        let starts = || self.clusters.iter().filter(|cluster| cluster.starts_word);
        let start = starts()
            .map(|cluster| cluster.bytes.start)
            .filter(|&start| start <= index)
            .max();
        let end = starts()
            .map(|cluster| cluster.bytes.start)
            .filter(|&start| start > index)
            .min();
        start.unwrap_or(0)..end.unwrap_or(self.len())
    }

    /// The stretches of the line that a part of the text covers, each from left to right.
    pub fn stretches(&self, part: &Range<usize>) -> Vec<(f32, f32)> {
        let mut stretches: Vec<(f32, f32)> = Vec::new();
        let covered =
            |cluster: &&Cluster| cluster.bytes.start < part.end && cluster.bytes.end > part.start;
        for cluster in self.clusters.iter().filter(covered) {
            let end = cluster.x + cluster.width;
            match stretches.last_mut() {
                Some(last) if (last.1 - cluster.x).abs() < TOUCHING => last.1 = end,
                _ => stretches.push((cluster.x, end)),
            }
        }
        stretches
    }

    fn is_word(&self, text: &str, cluster: &Cluster) -> bool {
        let first = text
            .get(cluster.bytes.clone())
            .and_then(|text| text.chars().next());
        cluster.starts_word && first.is_some_and(|letter| !letter.is_whitespace())
    }

    fn last_start(&self, counts: impl Fn(&Cluster) -> bool) -> usize {
        self.clusters
            .iter()
            .filter(|cluster| counts(cluster))
            .map(|cluster| cluster.bytes.start)
            .max()
            .unwrap_or(0)
    }

    /// How many letters are to the left of a caret.
    fn place(&self, caret: Caret) -> usize {
        let find = |counts: &dyn Fn(&Cluster) -> bool| self.clusters.iter().position(counts);
        let right_after = || {
            find(&|cluster| cluster.bytes.end == caret.index)
                .map(|at| at + usize::from(!self.clusters[at].backwards))
        };
        let right_before = || {
            find(&|cluster| cluster.bytes.start == caret.index)
                .map(|at| at + usize::from(self.clusters[at].backwards))
        };
        let found = if caret.after_letter {
            right_after().or_else(right_before)
        } else {
            right_before().or_else(right_after)
        };
        found.unwrap_or(0)
    }
}

/// Letters closer than this share one selection box, in logical pixels.
const TOUCHING: f32 = 0.01;

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Letters that are all ten pixels wide.
    pub(crate) fn line(text: &str) -> TextLine {
        let mut before = ' ';
        let clusters = text
            .char_indices()
            .enumerate()
            .map(|(place, (start, letter))| {
                let starts_word =
                    place == 0 || letter.is_alphanumeric() != before.is_alphanumeric();
                before = letter;
                Cluster {
                    bytes: start..start + letter.len_utf8(),
                    x: place as f32 * 10.0,
                    width: 10.0,
                    backwards: false,
                    starts_word,
                }
            });
        TextLine {
            clusters: clusters.collect(),
            height: 20.0,
            baseline: 15.0,
        }
    }

    /// "ab" and then three letters that are read from right to left.
    fn mixed() -> TextLine {
        let mut mixed = line("abFED");
        for (cluster, start) in mixed.clusters[2..].iter_mut().zip([4, 3, 2]) {
            cluster.bytes = start..start + 1;
            cluster.backwards = true;
        }
        mixed
    }

    #[test]
    fn a_click_goes_to_the_closest_gap() {
        let line = line("héy");
        assert_eq!(
            [-5.0, 4.0, 6.0, 16.0, 99.0].map(|x| line.caret_at(x).index),
            [0, 0, 1, 3, 4]
        );
        assert_eq!(line.x(line.caret_at(16.0)), 20.0);
        assert_eq!(TextLine::default().caret_at(5.0), Caret::default());
    }

    #[test]
    fn the_caret_crosses_mixed_directions_in_the_order_the_user_sees() {
        let line = mixed();
        let mut caret = Caret::default();
        let mut seen = vec![line.x(caret)];
        for _ in 0..5 {
            caret = line.right(caret);
            seen.push(line.x(caret));
        }
        assert_eq!(seen, [0.0, 10.0, 20.0, 30.0, 40.0, 50.0]);
        assert_eq!(line.right(caret), caret);
        for expected in [40.0, 30.0, 20.0, 10.0, 0.0] {
            caret = line.left(caret);
            assert_eq!(line.x(caret), expected);
        }
    }

    #[test]
    fn words_are_found_from_anywhere_in_them() {
        let text = "one  two, three";
        let line = line(text);
        assert_eq!(
            [0, 2, 4, 6, 10].map(|at| line.next_word(text, at)),
            [5, 5, 5, 8, 15]
        );
        assert_eq!(
            [15, 10, 8, 5, 0].map(|at| line.previous_word(text, at)),
            [10, 8, 5, 0, 0]
        );
        assert_eq!(line.word_around(6), 5..8);
        assert_eq!(line.word_around(3), 3..5);
        assert_eq!(line.word_around(15), 10..15);
        assert_eq!(TextLine::default().word_around(0), 0..0);
    }

    #[test]
    fn a_selection_over_mixed_directions_can_have_a_hole() {
        assert_eq!(line("hello").stretches(&(1..3)), [(10.0, 30.0)]);
        assert_eq!(mixed().stretches(&(1..3)), [(10.0, 20.0), (40.0, 50.0)]);
        assert!(line("hello").stretches(&(2..2)).is_empty());
    }
}
