//! Turns a list of nested boxes into positions.

mod flex;
mod solve;

pub use solve::Solver;

use crate::geometry::{Insets, Point, Size};

/// Which way a box lines up its children.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Direction {
    /// Left to right.
    Row,
    /// Top to bottom.
    #[default]
    Column,
}

/// Where children sit across the direction they are lined up in.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Align {
    /// At the start: the top of a row, or the left of a column.
    #[default]
    Start,
    /// In the middle.
    Center,
    /// At the end.
    End,
    /// As large as the box allows.
    Stretch,
}

/// Where children sit along the direction they are lined up in, when there is room to spare.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Justify {
    /// Packed at the start.
    #[default]
    Start,
    /// Packed in the middle.
    Center,
    /// Packed at the end.
    End,
    /// Spread out, with the first and last against the edges.
    Between,
}

/// How wide or tall something wants to be.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Length {
    /// As large as its content.
    #[default]
    Auto,
    /// A fixed number of logical pixels.
    Px(f32),
    /// A share of the free space. Two children with `Fill(1.0)` split it evenly.
    Fill(f32),
}

impl From<f32> for Length {
    fn from(pixels: f32) -> Self {
        Self::Px(pixels)
    }
}

/// Everything layout needs to know about one box. Sizes include its padding.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxLayout {
    /// How its children line up.
    pub direction: Direction,
    /// Whether a row that is too long continues on a new line.
    pub wrap: bool,
    /// Whether children stay as wide as they want when a row is too short, as in one that scrolls.
    pub keeps_sizes: bool,
    /// Whether it stays as wide as it wants itself when the row it is in is too short.
    pub keeps_width: bool,
    /// Space between children, and between lines when wrapping.
    pub gap: f32,
    /// Space between the edge and the content.
    pub padding: Insets,
    /// Placement across the direction.
    pub align: Align,
    /// Placement along the direction.
    pub justify: Justify,
    /// Wanted width.
    pub width: Length,
    /// Wanted height.
    pub height: Length,
    /// Never smaller than this.
    pub min: Size,
    /// Never larger than this. The minimum wins when they disagree.
    pub max: Size,
    /**
        How far from the top left of its parent's content it sits. A box with a place is as large
        as it wants, takes up no room, and may lie over others.
    */
    pub place: Option<Point>,
}

impl Default for BoxLayout {
    fn default() -> Self {
        Self {
            direction: Direction::default(),
            wrap: false,
            keeps_sizes: false,
            keeps_width: false,
            gap: 0.0,
            padding: Insets::default(),
            align: Align::default(),
            justify: Justify::default(),
            width: Length::default(),
            height: Length::default(),
            min: Size::default(),
            max: Size::new(f32::INFINITY, f32::INFINITY),
            place: None,
        }
    }
}

impl BoxLayout {
    pub(super) fn clamp_width(&self, width: f32) -> f32 {
        width
            .min(self.max.width)
            .max(self.min.width)
            .max(self.padding.horizontal())
    }

    pub(super) fn clamp_height(&self, height: f32) -> f32 {
        height
            .min(self.max.height)
            .max(self.min.height)
            .max(self.padding.vertical())
    }
}

/**
    One box in a flat list. Children follow their parent directly, so a box and everything inside
    it is the range from its own index up to `end`.
*/
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LayoutBox {
    /// Sizes and alignment.
    pub layout: BoxLayout,
    /// The index just past the last box inside this one.
    pub end: usize,
    /// Whether the size comes from content that is measured, such as text.
    pub measured: bool,
}
