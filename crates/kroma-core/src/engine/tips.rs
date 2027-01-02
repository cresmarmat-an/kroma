//! A few words beside something that the mouse has rested on for a while.

use std::rc::Rc;

use super::{Brush, Engine, Place, Viewport};
use crate::color::BLACK;
use crate::element::Node;
use crate::geometry::{Area, Size};
use crate::id::Id;
use crate::input::Event;
use crate::motion::Spring;
use crate::paint::Clip;
use crate::popup::{Anchor, place};
use crate::style::Style;
use crate::text::TextSpec;
use crate::theme::Theme;
use crate::transform::STILL;

/// Longer words continue on a new line, in logical pixels.
const WIDEST: f32 = 300.0;

/// The words that show now, and what the mouse has already moved on from.
#[derive(Clone, Copy, Debug)]
pub(super) struct Tips {
    shown: Option<Id>,
    /// Something that was clicked. Its words don't come back until the mouse left it.
    done: Option<Id>,
    opacity: Spring,
}

impl Tips {
    pub const NONE: Self = Self {
        shown: None,
        done: None,
        opacity: Spring::resting(0.0),
    };

    /// Shows the words more clearly. Returns whether that goes on.
    pub fn advance(&mut self, seconds: f32, duration: f32) -> bool {
        self.opacity.advance(seconds, duration);
        self.opacity.is_moving()
    }
}

impl Engine {
    /// What has words that wait to be shown.
    pub(super) fn waiting_tip(&self) -> Option<Id> {
        let id = self
            .input
            .hovered(&self.targets)
            .or(self.input.visible_focus())
            .filter(|id| self.tips.shown != Some(*id) && self.tips.done != Some(*id))?;
        let target = self.targets.iter().find(|target| target.id == id)?;
        self.tree.nodes[target.node].element.tip.as_ref()?;
        Some(id)
    }

    /// Shows the words of [`super::Frame::tip`]. Call this after the mouse has rested for a while.
    pub fn show_tip(&mut self, id: Id) {
        if self.waiting_tip() == Some(id) {
            self.tips.shown = Some(id);
            self.tips.opacity = Spring::resting(0.0);
            self.tips.opacity.aim(1.0);
        }
    }

    /// Takes the words away once they are in the way. Returns whether there were any.
    pub(super) fn tip_with(&mut self, event: &Event) -> bool {
        let under = self
            .input
            .hovered(&self.targets)
            .or(self.input.visible_focus());
        if self.tips.done.is_some_and(|done| under != Some(done)) {
            self.tips.done = None;
        }
        let acts = matches!(
            event,
            Event::Down(_)
                | Event::DownAgain(..)
                | Event::Key { down: true, .. }
                | Event::Typed(_)
                | Event::Scrolled { .. }
                | Event::Blurred
        );
        if acts {
            self.tips.done = under;
        }
        let gone = self
            .tips
            .shown
            .filter(|shown| acts || under != Some(*shown));
        if gone.is_some() {
            self.tips.shown = None;
        }
        gone.is_some()
    }

    pub(super) fn shown_tip(&self) -> Option<usize> {
        let shown = self.tips.shown?;
        self.tree.nodes.iter().position(|node| node.id == shown)
    }
}

impl Tips {
    /// Draws the words of an element close to it.
    pub fn paint(&self, brush: &mut Brush, node: &Node, at: Area, viewport: Viewport) {
        if let Some(text) = &node.element.tip {
            let words = Words {
                text,
                at,
                opacity: self.opacity.value(),
            };
            paint_words(brush, node, words, viewport);
        }
    }
}

/// A few words over the window.
pub(super) struct Words<'a> {
    pub text: &'a Rc<str>,
    /// What they belong to. They go below it if there is room.
    pub at: Area,
    pub opacity: f32,
}

pub(super) fn paint_words(brush: &mut Brush, node: &Node, words: Words, viewport: Viewport) {
    let Words { text, at, opacity } = words;
    let style = node.theme.style_of("tooltip").over(tip_style(&node.theme));
    let visual = style.resolve(0.0, 0.0, false);
    let spec = TextSpec {
        text: Rc::clone(text),
        family: style
            .font
            .clone()
            .unwrap_or_else(|| node.theme.font.clone()),
        size: style.font_size.unwrap_or(node.theme.font_size),
        weight: style.font_weight.unwrap_or(500.0),
        italic: style.italic.unwrap_or(false),
        joined: style.ligatures.unwrap_or(true),
        pieces: Rc::default(),
    };
    let padding = style.padding.unwrap_or_default();
    let room = brush.cache.shape(brush.engine, &spec, Some(WIDEST)).size;
    let size = Size::new(
        room.width.ceil() + padding.horizontal(),
        room.height + padding.vertical(),
    );
    // Centered under what they belong to, as far as the window has room.
    let from = Area::new(
        at.center().x - size.width / 2.0,
        at.y,
        size.width,
        at.height,
    );
    let corner = place(Anchor::Below(node.id), Some(from), size, viewport.size);
    let area = Area::new(corner.x, corner.y, size.width, size.height);
    let window = Clip {
        area: Area::new(0.0, 0.0, viewport.size.width, viewport.size.height),
        radius: 0.0,
        transform: STILL,
    };
    let mut paint = brush.painter(node, &Place::window(), window);
    paint.font = spec;
    paint.opacity = opacity;
    paint.panel(area, &visual);
    paint.text(area.inset(padding), text, visual.text);
}

/// Words on the opposite of the theme's background, so they stand out from any control.
fn tip_style(theme: &Theme) -> Style {
    let paper = theme.text.mix(theme.background, 0.08);
    Style::new()
        .fill(paper)
        .text(paper.readable_text())
        .radius(theme.radius * 0.6)
        .padding(theme.spacing, theme.spacing * 0.6)
        .font_size(theme.font_size * 0.9)
        .shadow(BLACK.alpha(0.2), 2.0, 8.0)
}
