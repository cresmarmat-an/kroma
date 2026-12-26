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
        Divides the room that is left into a panel and the rest. `size` is how wide or high the
        panel is, and the user changes it by dragging the edge between them:

        ```no_run
        # let mut width = 220.0;
        # kroma::run("Split", move |ui| {
        ui.split(
            kroma::Side::Left,
            &mut width,
            |ui| {
                ui.text("A panel");
            },
            |ui| {
                ui.text("Everything else");
            },
        );
        # });
        ```
    */
    pub fn split(
        &mut self,
        side: Side,
        size: &mut f32,
        panel: impl FnOnce(&mut Ui),
        rest: impl FnOnce(&mut Ui),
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
        let now = size.max(SMALLEST);
        let container = self.container("split", whole, Style::new(), |ui| {
            let mut moved = 0.0;
            let fixed = |ui: &mut Ui| {
                let (width, height) = if side.is_across() {
                    (now.into(), Length::Fill(1.0))
                } else {
                    (Length::Fill(1.0), now.into())
                };
                ui.pane(width, height, panel);
            };
            let free = |ui: &mut Ui| ui.pane(Length::Fill(1.0), Length::Fill(1.0), rest);
            if side.is_first() {
                fixed(ui);
                moved += ui.edge(side, now);
                free(ui);
            } else {
                free(ui);
                moved -= ui.edge(side, now);
                fixed(ui);
            }
            *size = (now + moved).max(SMALLEST);
        });
        container.builder.set_clips(container.element, true);
        container
    }

    fn pane(&mut self, width: Length, height: Length, content: impl FnOnce(&mut Ui)) {
        let layout = BoxLayout {
            gap: self.theme().spacing,
            width,
            height,
            ..BoxLayout::default()
        };
        self.container("pane", layout, Style::new(), content).clip();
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
