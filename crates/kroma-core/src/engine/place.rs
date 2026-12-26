//! How the elements around an element move, fade and cut it.

use crate::element::Node;
use crate::geometry::{Area, Point};
use crate::paint::Clip;
use crate::style::Visual;
use crate::transform::{STILL, Transform};

/// What an element inherits from the ones around it.
#[derive(Clone, Copy)]
pub(super) struct Place {
    pub transform: Transform,
    pub opacity: f32,
    /// What the element itself may draw in, if something around it cuts it off.
    pub clip: Option<Clip>,
    /// The same for the elements inside it, which may be scrolled too.
    inner_transform: Transform,
    inner_clip: Option<Clip>,
}

impl Place {
    /// Whether nothing drawn in an area of the layout would show.
    pub fn hides(&self, area: Area, window: Area) -> bool {
        let shown = self.clip.map_or(window, |clip| {
            clip.transform.bounds(clip.area).intersect(window)
        });
        let seen = self.transform.bounds(area).intersect(shown);
        seen.width <= 0.0 || seen.height <= 0.0
    }

    /// The window itself.
    const OUTSIDE: Self = Self {
        transform: STILL,
        inner_transform: STILL,
        opacity: 1.0,
        clip: None,
        inner_clip: None,
    };

    /// The place of something that belongs to the window and to nothing in it.
    pub fn window() -> Self {
        Self::OUTSIDE
    }

    /**
        The place of an element with this look, among the ones around it. `scrolled` is how far
        what is inside it has moved.
    */
    pub fn of(node: &Node, area: Area, visual: &Visual, scrolled: Point, around: &[Self]) -> Self {
        let parent = node.parent.map_or(Self::OUTSIDE, |parent| around[parent]);
        let own = Transform::around(area.center(), visual.scale, visual.turn);
        let transform = own.then(&parent.inner_transform);
        let clip = parent.inner_clip;
        let inner_clip = if node.element.clips || node.element.scrolling.is_some() {
            let edge = Clip {
                area,
                radius: visual.radius,
                transform,
            };
            Some(clip.map_or(edge, |clip| edge.inside(&clip)))
        } else {
            clip
        };
        let moved = Transform {
            offset: Point::new(-scrolled.x, -scrolled.y),
            ..STILL
        };
        Self {
            transform,
            inner_transform: moved.then(&transform),
            opacity: visual.opacity * parent.opacity,
            clip,
            inner_clip,
        }
    }
}
