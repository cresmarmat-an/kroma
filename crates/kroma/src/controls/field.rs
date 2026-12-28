//! Text that the user can change.

use std::ops::RangeInclusive;
use std::rc::Rc;

use kroma_core::builder::ElementRef;
use kroma_core::edit::Shown;
use kroma_core::element::Element;
use kroma_core::geometry::Size;
use kroma_core::input::Sense;
use kroma_core::layout::BoxLayout;
use kroma_core::look::FieldLook;
use kroma_core::scroll::{Axis, Scrolling};
use kroma_core::semantics::Role;
use kroma_core::style::Style;

use super::Response;
use super::button::DISABLED_OPACITY;
use crate::Ui;

const WIDTH: f32 = 220.0;
const NUMBER_WIDTH: f32 = 90.0;
const AREA_SIZE: Size = Size::new(320.0, 120.0);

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

    /**
        Adds a field for text with many lines. Long lines go on below, and it scrolls when the
        text gets too long for it. Files with thousands of lines are fine: a change only measures
        the line it is in, and only lines that show are drawn. Enter breaks the line, unless you
        ask for [`Response::submit_on_enter`]. For code, see [`Response::highlight`].
    */
    pub fn text_area(&mut self, label: impl AsRef<str>, text: &mut String) -> Response<'_, 'b> {
        let shown = Shown {
            many_lines: true,
            ..Shown::default()
        };
        let layout = BoxLayout {
            width: AREA_SIZE.width.into(),
            height: AREA_SIZE.height.into(),
            ..BoxLayout::default()
        };
        self.field_with(
            Element {
                layout,
                sense: Sense::Write,
                field: Some(shown),
                scrolling: Some(Scrolling::new(Axis::Down)),
                ..Element::new("text_area", Role::TextArea, label.as_ref())
            },
            text,
        )
    }

    /**
        Adds a field for a number. It takes the number in as soon as it makes sense and is in the
        range. Anything else is put right once the user leaves the field.
    */
    pub fn number_field(
        &mut self,
        label: impl AsRef<str>,
        number: &mut f64,
        range: RangeInclusive<f64>,
    ) -> Response<'_, 'b> {
        let layout = BoxLayout {
            width: NUMBER_WIDTH.into(),
            ..BoxLayout::default()
        };
        let element = self.add_field(Element {
            layout,
            sense: Sense::Edit,
            field: Some(Shown::default()),
            ..Element::new("number_field", Role::TextField, label.as_ref())
        });
        let id = self.builder.id(element);
        let draft = self.builder.draft(id).map(str::to_owned);
        let mut text = draft.unwrap_or_else(|| number.to_string());
        self.builder.edit(element, &mut text);
        let typed = text.trim().replace(',', ".").parse::<f64>().ok();
        let typed = typed.filter(|typed| range.contains(typed));
        let changed = typed.filter(|typed| self.builder.is_changed(element) && typed != number);
        if let Some(typed) = changed {
            *number = typed;
        }
        self.builder.set_changed(element, changed.is_some());
        let is_finished = self.builder.is_submitted(element) || !self.builder.is_focused(element);
        let draft = (!is_finished).then_some(text);
        self.builder.keep_draft(id, draft);
        Response {
            builder: self.builder,
            element,
        }
    }

    fn field(&mut self, label: &str, text: &mut String, secret: bool) -> Response<'_, 'b> {
        let shown = Shown {
            secret,
            ..Shown::default()
        };
        let layout = BoxLayout {
            width: WIDTH.into(),
            ..BoxLayout::default()
        };
        self.field_with(
            Element {
                layout,
                sense: Sense::Edit,
                field: Some(shown),
                ..Element::new("text_field", Role::TextField, label)
            },
            text,
        )
    }

    fn field_with(&mut self, field: Element, text: &mut String) -> Response<'_, 'b> {
        let element = self.add_field(field);
        self.builder.edit(element, text);
        Response {
            builder: self.builder,
            element,
        }
    }

    fn add_field(&mut self, field: Element) -> ElementRef {
        let theme = self.theme();
        let style = Style::new()
            .fill(theme.surface)
            .text(theme.text)
            .border(1.0, theme.outline)
            .radius(theme.radius)
            .padding(theme.spacing * 1.25, theme.spacing)
            .disabled(|style| style.opacity(DISABLED_OPACITY));
        self.builder.add(Element {
            style,
            look: Rc::new(FieldLook),
            ..field
        })
    }
}

impl Response<'_, '_> {
    /**
        Makes Enter send the text of a [`Ui::text_area`], as in a chat. [`Response::submitted`] says
        when that happens, and Shift with Enter breaks the line:

        ```no_run
        # let (mut message, mut sent) = (String::new(), Vec::new());
        # kroma::run("Chat", move |ui| {
        let field = ui.text_area("Message", &mut message).submit_on_enter(true);
        if field.submitted() {
            sent.push(std::mem::take(&mut message));
        }
        # });
        ```
    */
    pub fn submit_on_enter(self, sends: bool) -> Self {
        self.builder.set_enter_sends(self.element, sends);
        self
    }
}
