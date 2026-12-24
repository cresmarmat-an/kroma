//! A switch that is on or off.

use std::rc::Rc;

use kroma_core::color::WHITE;
use kroma_core::element::Element;
use kroma_core::geometry::{Area, Insets};
use kroma_core::input::Sense;
use kroma_core::layout::BoxLayout;
use kroma_core::look::State;
use kroma_core::paint::{Painter, TextPlace};
use kroma_core::semantics::Role;
use kroma_core::style::{Shadow, Style};

use super::Response;
use super::button::DISABLED_OPACITY;
use crate::Ui;

const TRACK_WIDTH: f32 = 36.0;
const TRACK_HEIGHT: f32 = 20.0;
const HANDLE_MARGIN: f32 = 3.0;
const LABEL_GAP: f32 = 10.0;
/// How much the handle stretches while it is held.
const HANDLE_STRETCH: f32 = 4.0;

impl<'b> Ui<'_, 'b> {
    /// Adds a switch that turns `on` on and off.
    pub fn toggle(&mut self, label: impl AsRef<str>, on: &mut bool) -> Response<'_, 'b> {
        // The track sits in the left padding, so only the label has to be measured.
        let padding = Insets {
            left: TRACK_WIDTH + LABEL_GAP,
            ..Insets::symmetric(0.0, HANDLE_MARGIN)
        };
        let style = Style::new()
            .text(self.theme().text)
            .disabled(|style| style.opacity(DISABLED_OPACITY));
        let element = self.builder.add(Element {
            layout: BoxLayout {
                padding,
                ..BoxLayout::default()
            },
            style,
            look: Rc::new(switch_look),
            fits_label: true,
            sense: Sense::Click,
            on: Some(*on),
            ..Element::new("toggle", Role::Switch, label.as_ref())
        });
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
}

fn switch_look(paint: &mut Painter, state: &State) {
    let theme = state.theme;
    let top = state.area.center().y - TRACK_HEIGHT / 2.0;
    let track = Area::new(state.area.x, top, TRACK_WIDTH, TRACK_HEIGHT);
    let off = theme
        .control
        .mix(theme.text, 0.18 + 0.08 * state.hover_amount);
    paint.rounded(
        track,
        TRACK_HEIGHT / 2.0,
        off.mix(theme.accent, state.on_amount),
    );

    let size = TRACK_HEIGHT - HANDLE_MARGIN * 2.0;
    let width = size + HANDLE_STRETCH * state.press_amount;
    let travel = TRACK_WIDTH - HANDLE_MARGIN * 2.0 - width;
    let left = track.x + HANDLE_MARGIN + travel * state.on_amount;
    let handle = Area::new(left, top + HANDLE_MARGIN, width, size);
    paint.shadow(
        handle,
        size / 2.0,
        Shadow {
            color: theme.shadow(),
            drop: 1.0,
            blur: 3.0,
        },
    );
    paint.rounded(handle, size / 2.0, WHITE);

    paint.text_at(
        state.content(),
        state.label,
        state.style.text,
        TextPlace::Start,
    );
}
