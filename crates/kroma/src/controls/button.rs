//! Something to click.

use std::rc::Rc;

use kroma_core::color::{BLACK, WHITE};
use kroma_core::element::Element;
use kroma_core::input::Sense;
use kroma_core::layout::BoxLayout;
use kroma_core::look::label_look;
use kroma_core::semantics::Role;
use kroma_core::style::Style;
use kroma_core::theme::Theme;

use super::Response;
use crate::Ui;

const LABEL_WEIGHT: f32 = 550.0;
pub(super) const DISABLED_OPACITY: f32 = 0.45;
/// How far a color moves towards black or white under the mouse, and when pressed.
const HOVER_TINT: f32 = 0.07;
const PRESS_TINT: f32 = 0.12;

impl<'b> Ui<'_, 'b> {
    /// Adds a button. Ask the result whether it was [`clicked`](Response::clicked).
    pub fn button(&mut self, label: impl AsRef<str>) -> Response<'_, 'b> {
        let style = plain_style(self.theme());
        self.any_button("button", label.as_ref(), style)
    }

    /// Adds the button for what most people came to do. One per window is enough.
    pub fn main_button(&mut self, label: impl AsRef<str>) -> Response<'_, 'b> {
        let style = main_style(self.theme());
        self.any_button("main_button", label.as_ref(), style)
    }

    fn any_button(&mut self, name: &'static str, label: &str, style: Style) -> Response<'_, 'b> {
        let layout = BoxLayout {
            // Half a word on a button says nothing, so the texts beside it give way first.
            keeps_width: self.builder.is_on_one_line(),
            ..BoxLayout::default()
        };
        let element = self.builder.add(Element {
            layout,
            style,
            look: Rc::new(label_look),
            fits_label: true,
            sense: Sense::Click,
            ..Element::new(name, Role::Button, label)
        });
        Response {
            builder: self.builder,
            element,
        }
    }
}

fn shared_style(theme: &Theme) -> Style {
    Style::new()
        .radius(theme.radius)
        .padding(theme.spacing * 2.0, theme.spacing)
        .font_weight(LABEL_WEIGHT)
        .disabled(|style| style.opacity(DISABLED_OPACITY))
}

pub(super) fn plain_style(theme: &Theme) -> Style {
    let tint = if theme.is_dark() { WHITE } else { BLACK };
    shared_style(theme)
        .fill(theme.control)
        .text(theme.text)
        .border(1.0, theme.outline)
        .hovered(|style| style.fill(theme.control.mix(tint, HOVER_TINT)))
        .pressed(|style| style.fill(theme.control.mix(tint, PRESS_TINT)))
}

fn main_style(theme: &Theme) -> Style {
    let text = theme.accent.readable_text();
    // Moving away from the text color keeps the label readable in every state.
    let tint = if text == WHITE { BLACK } else { WHITE };
    shared_style(theme)
        .fill(theme.accent)
        .text(text)
        .hovered(|style| style.fill(theme.accent.mix(tint, HOVER_TINT * 2.0)))
        .pressed(|style| style.fill(theme.accent.mix(tint, PRESS_TINT * 2.0)))
}
