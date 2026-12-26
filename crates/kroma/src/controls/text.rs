//! Words to read.

use std::rc::Rc;

use kroma_core::cursor::Cursor;
use kroma_core::element::Element;
use kroma_core::geometry::Area;
use kroma_core::input::Sense;
use kroma_core::look::{State, text_look};
use kroma_core::paint::Painter;
use kroma_core::semantics::Role;
use kroma_core::style::Style;

use super::Response;
use super::button::DISABLED_OPACITY;
use crate::Ui;

const HEADING_SCALE: f32 = 1.6;
const HEADING_WEIGHT: f32 = 650.0;

impl<'b> Ui<'_, 'b> {
    /// Adds text. It wraps when there isn't enough room.
    pub fn text(&mut self, text: impl AsRef<str>) -> Response<'_, 'b> {
        let style = Style::new().text(self.theme().text);
        self.words("text", Role::Text, text.as_ref(), style)
    }

    /// Adds text that matters less, such as a hint.
    pub fn quiet_text(&mut self, text: impl AsRef<str>) -> Response<'_, 'b> {
        let style = Style::new().text(self.theme().text_quiet);
        self.words("quiet_text", Role::Text, text.as_ref(), style)
    }

    /// Adds the title of a part of the window.
    pub fn heading(&mut self, text: impl AsRef<str>) -> Response<'_, 'b> {
        let theme = self.theme();
        let style = Style::new()
            .text(theme.text)
            .font_size(theme.font_size * HEADING_SCALE)
            .font_weight(HEADING_WEIGHT);
        self.words("heading", Role::Heading, text.as_ref(), style)
    }

    /**
        Adds words that open an address in the browser or the mail program when they are clicked.
        Only https, http and mailto addresses are opened.
    */
    pub fn link(&mut self, words: impl AsRef<str>, address: impl AsRef<str>) -> Response<'_, 'b> {
        let style = Style::new()
            .text(self.theme().accent)
            .radius(2.0)
            .disabled(|style| style.opacity(DISABLED_OPACITY));
        let element = self.builder.add(Element {
            style,
            look: Rc::new(link_look),
            fits_label: true,
            sense: Sense::Click,
            cursor: Some(Cursor::Hand),
            ..Element::new("link", Role::Link, words.as_ref())
        });
        self.builder.set_tip(element, address.as_ref());
        if self.builder.interaction(element).clicks > 0 {
            self.open_address(address.as_ref());
        }
        Response {
            builder: self.builder,
            element,
        }
    }

    fn words(
        &mut self,
        name: &'static str,
        role: Role,
        text: &str,
        style: Style,
    ) -> Response<'_, 'b> {
        let element = self.builder.add(Element {
            style,
            look: Rc::new(text_look),
            fits_label: true,
            ..Element::new(name, role, text)
        });
        if self.builder.is_on_one_line() {
            self.builder.set_one_line(element);
        }
        Response {
            builder: self.builder,
            element,
        }
    }
}

fn link_look(paint: &mut Painter, state: &State) {
    let color = state.style.text;
    text_look(paint, state);
    let line = Area {
        y: state.area.bottom() - 3.0,
        height: 1.0,
        ..state.area
    };
    paint.rect(line, color.alpha(0.35 + 0.65 * state.hover_amount));
}

impl Response<'_, '_> {
    /// Keeps text on one line. Where it doesn't fit, it ends with "…".
    pub fn one_line(self) -> Self {
        self.builder.set_one_line(self.element);
        self
    }
}
