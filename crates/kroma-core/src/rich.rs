//! Text whose parts look different.

use std::fmt;
use std::ops::Range;
use std::rc::Rc;

use crate::color::Color;
use crate::edit::Stretch;
use crate::text::Piece;

/// The styles of parts of a text.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rich {
    /// How their letters are set.
    pub pieces: Rc<[Piece]>,
    /// How each of them is painted.
    pub paints: Vec<Paint>,
}

/// How a part of a text is painted. That never changes where its letters are.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Paint {
    /// The color of the letters, if it isn't the one of the rest.
    pub color: Option<Color>,
    /// What lies behind them.
    pub fill: Option<Color>,
    /// Whether there is a line under them.
    pub underlined: bool,
    /// Whether there is a line through them.
    pub crossed_out: bool,
}

/// A part of a label that an element lies on, such as a link among other words.
#[derive(Clone, Debug)]
pub struct Part {
    /// The part, in bytes.
    pub bytes: Range<usize>,
    /// Where it shows, from the top left corner of the element.
    pub(crate) stretches: Rc<[Stretch]>,
}

impl Part {
    /// An element that lies on these bytes of the label around it.
    pub fn new(bytes: Range<usize>) -> Self {
        Self {
            bytes,
            stretches: Rc::default(),
        }
    }
}

type Colors = dyn Fn(usize, &str) -> Vec<(Range<usize>, Color)>;

/// Gives the parts of a line their colors. It gets the number of the line, and what is on it.
#[derive(Clone)]
pub struct Highlighter(Rc<Colors>);

impl Highlighter {
    /// Asks a function for the colors of each line that shows, whenever it is drawn.
    pub fn new(colors: impl Fn(usize, &str) -> Vec<(Range<usize>, Color)> + 'static) -> Self {
        Self(Rc::new(colors))
    }

    /// The colored parts of a line. Those that make no sense are put right or left out.
    pub(crate) fn colors(&self, number: usize, line: &str) -> Vec<(Range<usize>, Color)> {
        let mut colors = (self.0)(number, line);
        colors.retain_mut(|(bytes, _)| {
            bytes.start = line.floor_char_boundary(bytes.start);
            bytes.end = line.ceil_char_boundary(bytes.end);
            bytes.start < bytes.end
        });
        colors
    }
}

impl fmt::Debug for Highlighter {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("Highlighter")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::BLACK;

    #[test]
    fn colors_that_make_no_sense_do_no_harm() {
        let ranges = [0..1, 5..900, 7..7, 1..2, 40..50];
        let odd = Highlighter::new(move |_, _| ranges.iter().map(|r| (r.clone(), BLACK)).collect());
        let colors = odd.colors(0, "hé you");
        let ranges: Vec<_> = colors.into_iter().map(|(bytes, _)| bytes).collect();
        assert_eq!(ranges, [0..1, 5..7, 1..3]);
        assert!(odd.colors(0, "").is_empty());
    }
}
