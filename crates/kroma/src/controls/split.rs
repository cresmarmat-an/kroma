//! Panels with an edge that can be dragged.

use std::rc::Rc;

use kroma_core::cursor::Cursor;
use kroma_core::element::Element;
use kroma_core::geometry::{Area, Point};
use kroma_core::input::Sense;
use kroma_core::layout::{Align, BoxLayout, Direction, Length};
use kroma_core::look::State;
use kroma_core::paint::Painter;
use kroma_core::semantics::{Role, Value};
use kroma_core::style::Style;
use kroma_core::theme::Theme;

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
/// The room that a thin edge takes.
const LINE: f32 = 1.0;
/// No part gets smaller than this, unless the app says so.
const SMALLEST: f32 = 48.0;
/// An arrow key moves the edge this far.
const STEP: f32 = 16.0;

/// How large the panel is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Measure {
    /// In logical pixels.
    Pixels(f32),
    /// From 0 to 1, as a share of all the room there is.
    Share(f32),
}

/**
    How [`Ui::split_with`] divides the room:

    ```
    use kroma::{Side, Split};

    // A quarter of the room, however large the window is.
    let files = Split::share(Side::Left, 0.25);
    // Two panels that touch, with only a line between them.
    let log = Split::new(Side::Bottom, 180.0).thin();
    ```
*/
#[derive(Clone, Debug, PartialEq)]
pub struct Split {
    side: Side,
    start: Measure,
    thin: bool,
    smallest_panel: f32,
    smallest_rest: f32,
}

impl Split {
    /// A panel that starts out this wide or this high, in logical pixels.
    pub fn new(side: Side, start: f32) -> Self {
        Self::starting(side, Measure::Pixels(start))
    }

    /// A panel that has this share of the room, from 0 to 1, also when the window changes.
    pub fn share(side: Side, start: f32) -> Self {
        Self::starting(side, Measure::Share(start.clamp(0.0, 1.0)))
    }

    fn starting(side: Side, start: Measure) -> Self {
        Self {
            side,
            start,
            thin: false,
            smallest_panel: SMALLEST,
            smallest_rest: SMALLEST,
        }
    }

    /// Lets the parts touch, with only a thin line between them. It is as easy to catch.
    pub fn thin(mut self) -> Self {
        self.thin = true;
        self
    }

    /// Sets how small the user can make the panel and the rest, in logical pixels.
    pub fn smallest(mut self, panel: f32, rest: f32) -> Self {
        (self.smallest_panel, self.smallest_rest) = (panel.max(0.0), rest.max(0.0));
        self
    }

    /// The room between the two parts.
    fn gap(&self) -> f32 {
        if self.thin { LINE } else { GRIP }
    }

    /// The smallest and the largest the panel can be if this much room is there.
    fn limits(&self, room: f32) -> (f32, f32) {
        let both = (room - self.gap()).max(0.0);
        // In a window too small for both, each gives up the same share.
        let wanted = self.smallest_panel + self.smallest_rest;
        let shrunk = if wanted > both { both / wanted } else { 1.0 };
        let smallest = self.smallest_panel * shrunk;
        (smallest, (both - self.smallest_rest * shrunk).max(smallest))
    }

    /// How large the panel wants to be, before the limits.
    fn wanted(&self, remembered: Option<f32>, room: f32) -> f32 {
        match self.start {
            Measure::Pixels(start) => remembered.unwrap_or(start),
            Measure::Share(start) => remembered.unwrap_or(start) * room,
        }
    }

    /// What to remember about a panel that the user made this large.
    fn noted(&self, size: f32, room: f32) -> f32 {
        match self.start {
            Measure::Pixels(_) => size,
            Measure::Share(_) => size / room.max(1.0),
        }
    }
}

/// A line between two parts that lights up when the user can drag it.
pub(super) fn edge_style(theme: &Theme) -> Style {
    let lit = |style: Style| style.fill(theme.accent);
    Style::new().fill(theme.outline).hovered(lit).pressed(lit)
}

impl<'b> Ui<'_, 'b> {
    /**
        Divides the room that is left into a panel and the rest, with an edge between them that
        the user can drag. A double click puts it back. The panel starts out this wide, or this
        high, and Kroma remembers what the user made of it as long as it shows. Your code is run
        once for each part:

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

        The line between them has the color of the theme's outline. A theme can give it another one:
        `theme.control("split_edge", Style::new().fill(color))`, with `hovered` and `pressed` for
        what it looks like while it is used.
    */
    pub fn split(
        &mut self,
        side: Side,
        start: f32,
        content: impl FnMut(&mut Ui, Part),
    ) -> Container<'_, 'b> {
        self.split_with(Split::new(side, start), content)
    }

    /// Does the same as [`Ui::split`], with more to say about how: see [`Split`].
    pub fn split_with(
        &mut self,
        split: Split,
        mut content: impl FnMut(&mut Ui, Part),
    ) -> Container<'_, 'b> {
        let side = split.side;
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
            // Before the first layout nobody knows how much room there is.
            let size = ui.builder.laid_out_size(id).unwrap_or(ui.window_size());
            let room = if side.is_across() {
                size.width
            } else {
                size.height
            };
            let limits = split.limits(room);
            let wanted = split.wanted(ui.builder.recall(id), room);
            let now = wanted.clamp(limits.0, limits.1);
            let parts = if side.is_first() {
                [Part::Panel, Part::Rest]
            } else {
                [Part::Rest, Part::Panel]
            };
            ui.pane(side, now, parts[0], &mut content);
            let mut moved = Moved::Not;
            if split.thin {
                ui.line(side);
            } else {
                moved = ui.edge(side, now, limits, None);
            }
            ui.pane(side, now, parts[1], &mut content);
            if split.thin {
                let start = if side.is_first() {
                    now
                } else {
                    room - now - LINE
                };
                let place = start + (LINE - GRIP) / 2.0;
                moved = ui.edge(side, now, limits, Some(place));
            }
            match moved {
                Moved::Not => {}
                Moved::Back => ui.builder.forget(id),
                Moved::To(size) => {
                    let size = size.clamp(limits.0, limits.1);
                    ui.builder.remember(id, split.noted(size, room));
                }
            }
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

    /// Makes the room between two parts that touch. The edge itself lies over it.
    fn line(&mut self, side: Side) {
        let (width, height) = along(side, LINE);
        self.builder.add(Element {
            layout: BoxLayout {
                width,
                height,
                ..BoxLayout::default()
            },
            ..Element::new("line", Role::Group, "")
        });
    }

    /// The edge between two parts, at a place of its own or where the layout puts it.
    fn edge(&mut self, side: Side, now: f32, limits: (f32, f32), place: Option<f32>) -> Moved {
        let across = side.is_across();
        let (width, height) = along(side, GRIP);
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
            paint.rounded(line, 0.0, state.style.fill.clone());
        };
        let place = place.map(|place| {
            if across {
                Point::new(place, 0.0)
            } else {
                Point::new(0.0, place)
            }
        });
        let element = self.builder.add(Element {
            layout: BoxLayout {
                width,
                height,
                place,
                ..BoxLayout::default()
            },
            style: edge_style(self.theme()),
            look: Rc::new(look),
            sense: Sense::Drag,
            value: Some(Value {
                now,
                min: limits.0,
                max: limits.1,
            }),
            cursor: Some(if across {
                Cursor::ResizeAcross
            } else {
                Cursor::ResizeDown
            }),
            ..Element::new("split_edge", Role::Separator, "Edge of the panel")
        });
        let interaction = self.builder.interaction(element);
        if interaction.double {
            return Moved::Back;
        }
        if let Some(size) = interaction.set {
            return Moved::To(size);
        }
        let dragged = if across {
            interaction.dragged.x
        } else {
            interaction.dragged.y
        };
        // The arrow keys count up as more, and an edge that goes down gives more at the top.
        let moved = dragged + interaction.steps * STEP;
        if moved == 0.0 {
            return Moved::Not;
        }
        Moved::To(now + if side.is_first() { moved } else { -moved })
    }
}

/// What the user did to an edge.
enum Moved {
    Not,
    /// To where it started.
    Back,
    /// So that the panel would be this large.
    To(f32),
}

/// The width and height of something this thick between two parts.
fn along(side: Side, thick: f32) -> (Length, Length) {
    if side.is_across() {
        (thick.into(), Length::Fill(1.0))
    } else {
        (Length::Fill(1.0), thick.into())
    }
}
