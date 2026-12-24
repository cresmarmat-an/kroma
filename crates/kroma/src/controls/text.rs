//! Words to read.

use std::rc::Rc;

use kroma_core::element::Element;
use kroma_core::look::text_look;
use kroma_core::semantics::Role;
use kroma_core::style::Style;

use super::{Response, blank};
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
            ..blank(name, role, text)
        });
        Response {
            builder: self.builder,
            element,
        }
    }
}
