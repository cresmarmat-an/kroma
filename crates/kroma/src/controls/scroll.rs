//! Room for more than fits.

use std::rc::Rc;

use kroma_core::geometry::{Insets, Point};
use kroma_core::layout::{Align, BoxLayout, Direction, Length};
use kroma_core::look::{Look, scroll_bar_look};
use kroma_core::scroll::{Axis, Scrolling};
use kroma_core::style::Style;

use super::Container;
use crate::Ui;

impl<'b> Ui<'_, 'b> {
    /**
        Puts things below each other and lets the user scroll when they don't fit. It takes the
        room that is left, unless you give it a height.
    */
    pub fn scroll(&mut self, content: impl FnOnce(&mut Ui)) -> Container<'_, 'b> {
        self.scrolling(Axis::Down, content)
    }

    /// Puts things side by side and lets the user scroll across when they don't fit.
    pub fn scroll_across(&mut self, content: impl FnOnce(&mut Ui)) -> Container<'_, 'b> {
        self.scrolling(Axis::Across, content)
    }

    /**
        Shows a list of any length, in rows of the same height. Only the rows on screen are asked
        for, so a million of them cost no more than fifty.
    */
    pub fn list(
        &mut self,
        count: usize,
        row_height: f32,
        mut row: impl FnMut(&mut Ui, usize),
    ) -> Container<'_, 'b> {
        self.scroll(|ui| {
            let (from, to) = ui.builder.visible_stretch();
            let whole = BoxLayout {
                width: Length::Fill(1.0),
                height: (row_height * count as f32).into(),
                ..BoxLayout::default()
            };
            let first = (from / row_height).floor().max(0.0) as usize;
            let last = ((to / row_height).ceil().max(0.0) as usize).min(count);
            ui.container("rows", whole, Style::new(), |ui| {
                for index in first..last {
                    let place = BoxLayout {
                        direction: Direction::Row,
                        place: Some(Point::new(0.0, row_height * index as f32)),
                        width: Length::Fill(1.0),
                        height: row_height.into(),
                        align: Align::Center,
                        ..BoxLayout::default()
                    };
                    ui.key(index)
                        .container("list row", place, Style::new(), |ui| row(ui, index));
                }
            });
        })
        .gap(0.0)
    }

    fn scrolling(&mut self, axis: Axis, content: impl FnOnce(&mut Ui)) -> Container<'_, 'b> {
        let theme = self.theme();
        let layout = BoxLayout {
            direction: match axis {
                Axis::Across => Direction::Row,
                Axis::Down => Direction::Column,
            },
            keeps_sizes: true,
            gap: theme.spacing,
            // Rings around focused controls need this much, or the edge would cut them off.
            padding: Insets::all(theme.spacing / 2.0),
            width: Length::Fill(1.0),
            height: match axis {
                Axis::Across => Length::Auto,
                Axis::Down => Length::Fill(1.0),
            },
            ..BoxLayout::default()
        };
        let container = self.container("scroll", layout, Style::new(), content);
        let scrolling = Scrolling {
            axis,
            follows_end: false,
            bar: Rc::new(scroll_bar_look),
        };
        container
            .builder
            .set_scrolling(container.element, scrolling);
        container
    }
}

impl Container<'_, '_> {
    /// Keeps a scrolling container at its end when something is added there, as in a log or chat.
    pub fn follow_end(self) -> Self {
        self.builder
            .change_scrolling(self.element, |scrolling| scrolling.follows_end = true);
        self
    }

    /// Replaces how the handle of a scrolling container is drawn. Its area is the handle's.
    pub fn bar(self, look: impl Look) -> Self {
        self.builder
            .change_scrolling(self.element, |scrolling| scrolling.bar = Rc::new(look));
        self
    }
}
