//! One line of text that the user can change.

use std::rc::Rc;

use kroma_core::edit::Shown;
use kroma_core::element::Element;
use kroma_core::input::Sense;
use kroma_core::layout::BoxLayout;
use kroma_core::look::FieldLook;
use kroma_core::semantics::Role;
use kroma_core::style::Style;

use super::Response;
use super::button::DISABLED_OPACITY;
use crate::Ui;

const WIDTH: f32 = 220.0;

impl<'b> Ui<'_, 'b> {
    /**
        Adds a field for one line of text. The label is what a screen reader says, so show it
        beside the field too. Whatever the user types is in `text` when this returns.
    */
    pub fn text_field(&mut self, label: impl AsRef<str>, text: &mut String) -> Response<'_, 'b> {
        self.field(label.as_ref(), text, false)
    }

    /// Adds a text field that shows a dot for each letter. Nothing in it can be copied.
    pub fn password_field(
        &mut self,
        label: impl AsRef<str>,
        text: &mut String,
    ) -> Response<'_, 'b> {
        self.field(label.as_ref(), text, true)
    }

    fn field(&mut self, label: &str, text: &mut String, secret: bool) -> Response<'_, 'b> {
        let theme = self.theme();
        let layout = BoxLayout {
            width: WIDTH.into(),
            ..BoxLayout::default()
        };
        let style = Style::new()
            .fill(theme.surface)
            .text(theme.text)
            .border(1.0, theme.outline)
            .radius(theme.radius)
            .padding(theme.spacing * 1.25, theme.spacing)
            .disabled(|style| style.opacity(DISABLED_OPACITY));
        let element = self.builder.add(Element {
            layout,
            style,
            look: Rc::new(FieldLook),
            sense: Sense::Edit,
            field: Some(Shown {
                secret,
                ..Shown::default()
            }),
            ..Element::new("text_field", Role::TextField, label)
        });
        self.builder.edit(element, text);
        Response {
            builder: self.builder,
            element,
        }
    }
}
