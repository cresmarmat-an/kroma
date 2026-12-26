//! Panels with an edge that can be dragged.

use std::rc::Rc;

use kroma_core::cursor::Cursor;
use kroma_core::element::Element;
use kroma_core::geometry::Area;
use kroma_core::input::Sense;
use kroma_core::layout::{Align, BoxLayout, Direction, Length};
use kroma_core::look::State;
use kroma_core::paint::Painter;
use kroma_core::semantics::{Role, Value};
use kroma_core::style::Style;

use super::Container;
use crate::Ui;

/// Where a panel sits in what [`Ui::split`] divides.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Side {
    /// On the left, with an edge that moves left and right.
    Left,
    /// On the right.
    Right,
    /// At the top, with an edge that moves up and down.
    Top,
    /// At the bottom.
    Bottom,
}

/// What [`Ui::split`] asks your code for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Part {
    /// The panel, which has the size that the user gave it.
    Panel,
    /// Everything beside it.
    Rest,
}

impl Side {
    fn is_across(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }

    fn is_first(self) -> bool {
        matches!(self, Self::Left | Self::Top)
    }
}

/// The mouse can take the edge this close to it, in logical pixels.
const GRIP: f32 = 9.0;
/// No panel gets smaller than this.
const SMALLEST: f32 = 48.0;
/// An arrow key moves the edge this far.
const STEP: f32 = 16.0;

impl<'b> Ui<'_, 'b> {
    /**
        Divides the room that is left into a panel and the rest, with an edge between them that
        the user can drag. The panel starts out this wide, or this high, and Kroma remembers what
        the user made of it as long as it shows. Your code is run once for each part:

        ```no_run
        # use kroma::{Part, Side};
        # kroma::run("Split", |ui| {
        ui.split(Side::Left, 220.0, |ui, part| {
            match part {
                Part::Panel => ui.text("A panel"),
                Part::Rest => ui.text("Everything else"),
            };
        });
        # });
        ```
    */
    pub fn split(
        &mut self,
        side: Side,
        start: f32,
        mut content: impl FnMut(&mut Ui, Part),
    ) -> Container<'_, 'b> {
        let whole = BoxLayout {
            direction: if side.is_across() {
                Direction::Row
            } else {
                Direction::Column
            },
            align: Align::Stretch,
            width: Length::Fill(1.0),
            height: Length::Fill(1.0),
            ..BoxLayout::default()
        };
        let container = self.container("split", whole, Style::new(), |ui| {
            let id = ui.builder.open_id();
            let now = ui.builder.recall(id).unwrap_or(start).max(SMALLEST);
            let parts = if side.is_first() {
                [Part::Panel, Part::Rest]
            } else {
                [Part::Rest, Part::Panel]
            };
            ui.pane(side, now, parts[0], &mut content);
            let moved = ui.edge(side, now);
            ui.pane(side, now, parts[1], &mut content);
            let grown = if side.is_first() { moved } else { -moved };
            ui.builder.remember(id, (now + grown).max(SMALLEST));
        });
        container.builder.set_clips(container.element, true);
        container
    }

    fn pane(&mut self, side: Side, size: f32, part: Part, content: &mut dyn FnMut(&mut Ui, Part)) {
        let rest = Length::Fill(1.0);
        let (width, height) = match part {
            Part::Rest => (rest, rest),
            Part::Panel if side.is_across() => (size.into(), rest),
            Part::Panel => (rest, size.into()),
        };
        let layout = BoxLayout {
            gap: self.theme().spacing,
            width,
            height,
            ..BoxLayout::default()
        };
        self.container("pane", layout, Style::new(), |ui| content(ui, part))
            .clip();
    }

    /// The edge between two panels. Returns how far it was moved, right and down being positive.
    fn edge(&mut self, side: Side, now: f32) -> f32 {
        let across = side.is_across();
        let (width, height) = if across {
            (GRIP.into(), Length::Fill(1.0))
        } else {
            (Length::Fill(1.0), GRIP.into())
        };
        let look = move |paint: &mut Painter, state: &State| {
            let lit = state.hover_amount.max(state.press_amount);
            let thick = 1.0 + 1.5 * lit;
            let middle = state.area.center();
            let line = if across {
                Area::new(
                    middle.x - thick / 2.0,
                    state.area.y,
                    thick,
                    state.area.height,
                )
            } else {
                Area::new(
                    state.area.x,
                    middle.y - thick / 2.0,
                    state.area.width,
                    thick,
                )
            };
            let theme = state.theme;
            paint.rect(line, theme.outline.mix(theme.accent, lit));
        };
        let element = self.builder.add(Element {
            layout: BoxLayout {
                width,
                height,
                ..BoxLayout::default()
            },
            look: Rc::new(look),
            sense: Sense::Drag,
            value: Some(Value {
                now,
                min: SMALLEST,
                max: f32::MAX,
            }),
            cursor: Some(if across {
                Cursor::ResizeAcross
            } else {
                Cursor::ResizeDown
            }),
            ..Element::new("edge", Role::Separator, "Edge of the panel")
        });
        let interaction = self.builder.interaction(element);
        let dragged = if across {
            interaction.dragged.x
        } else {
            interaction.dragged.y
        };
        // The arrow keys count up as more, and an edge that goes down gives more at the top.
        dragged + interaction.steps * STEP
    }
}
