//! Boxes to tick, and circles of which only one is on.

use std::rc::Rc;

use kroma_core::builder::ElementRef;
use kroma_core::element::Element;
use kroma_core::geometry::{Area, Insets};
use kroma_core::input::{Roving, Sense};
use kroma_core::layout::BoxLayout;
use kroma_core::look::{Look, State};
use kroma_core::paint::{Painter, TextPlace};
use kroma_core::semantics::Role;
use kroma_core::style::Style;

use super::button::DISABLED_OPACITY;
use super::menu::tick;
use super::{Container, Response};
use crate::Ui;

const BOX: f32 = 18.0;
const LABEL_GAP: f32 = 9.0;
const CORNER: f32 = 5.0;
const MARGIN: f32 = 3.0;

impl<'b> Ui<'_, 'b> {
    /// Adds a box that ticks `on`. For a setting that works at once, use [`Ui::toggle`].
    pub fn checkbox(&mut self, label: impl AsRef<str>, on: &mut bool) -> Response<'_, 'b> {
        let element = self.choice("checkbox", Role::CheckBox, label.as_ref(), *on, box_look);
        if self.builder.interaction(element).clicks > 0 {
            *on = !*on;
            self.builder.set_on(element, *on);
            self.builder.set_changed(element, true);
        }
        Response {
            builder: self.builder,
            element,
        }
    }

    /**
        Adds one of several choices. It is on while `chosen` is this `value`, and a click makes it
        so. Put the ones that belong together in a [`Ui::radio_group`].
    */
    pub fn radio<T: PartialEq>(
        &mut self,
        label: impl AsRef<str>,
        chosen: &mut T,
        value: T,
    ) -> Response<'_, 'b> {
        let is_on = *chosen == value;
        let element = self.choice("radio", Role::RadioButton, label.as_ref(), is_on, dot_look);
        if self.builder.interaction(element).clicks > 0 && !is_on {
            *chosen = value;
            self.builder.set_on(element, true);
            self.builder.set_changed(element, true);
        }
        Response {
            builder: self.builder,
            element,
        }
    }

    /// Holds [`Ui::radio`]s that belong together, so the arrow keys go through them.
    pub fn radio_group(&mut self, content: impl FnOnce(&mut Ui)) -> Container<'_, 'b> {
        let column = self.column(content);
        column.builder.set_roves(
            column.element,
            Roving {
                across: false,
                picks: true,
            },
        );
        column
    }

    fn choice(
        &mut self,
        name: &'static str,
        role: Role,
        label: &str,
        on: bool,
        look: impl Look,
    ) -> ElementRef {
        // The box sits in the left padding, so only the label has to be measured.
        let padding = Insets {
            left: BOX + LABEL_GAP,
            ..Insets::symmetric(0.0, MARGIN)
        };
        let style = Style::new()
            .text(self.theme().text)
            .disabled(|style| style.opacity(DISABLED_OPACITY));
        self.builder.add(Element {
            layout: BoxLayout {
                padding,
                ..BoxLayout::default()
            },
            style,
            look: Rc::new(look),
            fits_label: true,
            sense: Sense::Click,
            on: Some(on),
            ..Element::new(name, role, label)
        })
    }
}

fn box_look(paint: &mut Painter, state: &State) {
    let square = mark(paint, state, CORNER);
    if state.on_amount > 0.0 {
        let color = state.theme.accent.readable_text().alpha(state.on_amount);
        tick(paint, square.center(), BOX * 0.72, color);
    }
}

fn dot_look(paint: &mut Painter, state: &State) {
    let circle = mark(paint, state, BOX / 2.0);
    if state.on_amount > 0.0 {
        let radius = BOX * 0.2 * state.on_amount;
        paint.circle(circle.center(), radius, state.theme.accent.readable_text());
    }
}

/// Draws the words, and the outline before them that fills when it is on.
fn mark(paint: &mut Painter, state: &State, radius: f32) -> Area {
    let theme = state.theme;
    let square = Area::new(state.area.x, state.area.center().y - BOX / 2.0, BOX, BOX);
    let line = theme
        .outline
        .mix(theme.text, 0.25 + 0.3 * state.hover_amount);
    let inside = theme.control.mix(theme.text, 0.1 * state.press_amount);
    paint.rounded(square, radius, inside.mix(theme.accent, state.on_amount));
    let edge = line.mix(theme.accent, state.on_amount);
    paint.outline(square, radius, 1.5, edge);
    let color = state.style.text;
    paint.text_at(state.content(), state.label, color, TextPlace::Start);
    square
}
