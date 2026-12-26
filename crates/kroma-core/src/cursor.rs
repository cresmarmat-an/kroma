//! What the mouse looks like.

/// What the mouse should look like where it is.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[non_exhaustive]
pub enum Cursor {
    /// The usual arrow.
    #[default]
    Arrow,
    /// The upright bar that goes between letters.
    Text,
    /// A hand that points, as over a link.
    Hand,
    /// An open hand, over something that can be dragged.
    Grab,
    /// A closed hand, while something is dragged.
    Grabbing,
    /// Arrows left and right, over an edge that moves that way.
    ResizeAcross,
    /// Arrows up and down, over an edge that moves that way.
    ResizeDown,
    /// Thin crossing lines, for picking an exact place.
    Cross,
    /// A sign that nothing can be done here.
    Forbidden,
    /// No mouse at all.
    Hidden,
}
