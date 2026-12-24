//! How a path is drawn as a line.

/// How a line ends.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum Ends {
    /// With half a circle past the last point.
    #[default]
    Round,
    /// Straight, right at the last point.
    Flat,
}

/// How two lines meet.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum Corners {
    /// Rounded off.
    #[default]
    Round,
    /// With a point. Very narrow corners are rounded anyway, or the point would never end.
    Sharp,
}

/// A line along a path. A plain number is a line of that width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    /// Thickness in logical pixels. The path runs through the middle of it.
    pub width: f32,
    /// How it ends.
    pub ends: Ends,
    /// How it turns.
    pub corners: Corners,
    /// The lengths of a dash and of the space after it.
    pub dashes: Option<(f32, f32)>,
}

impl Stroke {
    /// A line with round ends and round corners.
    pub const fn new(width: f32) -> Self {
        Self {
            width,
            ends: Ends::Round,
            corners: Corners::Round,
            dashes: None,
        }
    }

    /// Ends the line right at its last point.
    pub const fn flat(self) -> Self {
        Self {
            ends: Ends::Flat,
            ..self
        }
    }

    /// Gives corners a point.
    pub const fn sharp(self) -> Self {
        Self {
            corners: Corners::Sharp,
            ..self
        }
    }

    /// Breaks the line up. Round ends make each dash longer by the width of the line.
    pub const fn dashed(self, dash: f32, space: f32) -> Self {
        Self {
            dashes: Some((dash, space)),
            ..self
        }
    }
}

impl From<f32> for Stroke {
    fn from(width: f32) -> Self {
        Self::new(width)
    }
}
