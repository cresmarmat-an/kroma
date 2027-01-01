//! What a control hands back: ways to change it, and what the user did to it.

use std::rc::Rc;

use kroma_core::builder::{Builder, ElementRef};
use kroma_core::cursor::Cursor;
use kroma_core::layout::Length;
use kroma_core::look::Look;
use kroma_core::path::Path;
use kroma_core::style::Style;

/// A control that was just added.
pub struct Response<'a, 'b> {
    pub(crate) builder: &'a mut Builder<'b>,
    pub(crate) element: ElementRef,
}

impl Response<'_, '_> {
    /// Changes how this one control looks. What the style leaves out stays as it is.
    pub fn style(self, style: Style) -> Self {
        self.builder.restyle(self.element, style);
        self
    }

    /// Replaces how this control is drawn. Clicks, keyboard and screen readers keep working.
    pub fn look(self, look: impl Look) -> Self {
        self.builder.redraw_with(self.element, Rc::new(look));
        self
    }

    /// Lets a look draw this far outside the control, in logical pixels, as for a wide glow.
    pub fn spill(self, distance: f32) -> Self {
        self.builder.set_spill(self.element, distance);
        self
    }

    /**
        Makes only a part of the control react to the user, for controls that aren't boxes. The
        path is measured from the control's top left corner.
    */
    pub fn form(self, form: Path) -> Self {
        self.builder.set_form(self.element, form);
        self
    }

    /// Sets the width. A plain number is in logical pixels.
    pub fn width(self, width: impl Into<Length>) -> Self {
        self.builder
            .relayout(self.element, |layout| layout.width = width.into());
        self
    }

    /// Sets the height. A plain number is in logical pixels.
    pub fn height(self, height: impl Into<Length>) -> Self {
        self.builder
            .relayout(self.element, |layout| layout.height = height.into());
        self
    }

    /// Grays the control out and ignores the user.
    pub fn disabled(self, disabled: bool) -> Self {
        self.builder.set_disabled(self.element, disabled);
        self
    }

    /// Whether it was clicked, tapped, or activated by keyboard or screen reader.
    pub fn clicked(&self) -> bool {
        self.builder.interaction(self.element).clicks > 0
    }

    /// Says what belongs in a text field, for as long as it is empty.
    pub fn hint(self, hint: impl AsRef<str>) -> Self {
        self.builder.set_hint(self.element, hint.as_ref());
        self
    }

    /// Whether it was clicked twice in a row, as to open a file.
    pub fn double_clicked(&self) -> bool {
        self.builder.interaction(self.element).double
    }

    /// Whether it was clicked with the middle mouse button, as to close a tab.
    pub fn middle_clicked(&self) -> bool {
        self.builder.interaction(self.element).middle_clicks > 0
    }

    /// Shows a few words beside it after the mouse has rested on it. Screen readers say them too.
    pub fn tooltip(self, words: impl AsRef<str>) -> Self {
        self.builder.set_tip(self.element, words.as_ref());
        self
    }

    /// Sets what the mouse looks like over it.
    pub fn cursor(self, cursor: Cursor) -> Self {
        self.builder.set_cursor(self.element, cursor);
        self
    }

    /// Whether the user has just changed its text, its number, or whether it is on.
    pub fn changed(&self) -> bool {
        self.builder.is_changed(self.element)
    }

    /**
        Whether the user has just pressed Enter in a text field. In a text area, that needs
        [`Response::submit_on_enter`].
    */
    pub fn submitted(&self) -> bool {
        self.builder.is_submitted(self.element)
    }

    /// Whether it has the keyboard.
    pub fn focused(&self) -> bool {
        self.builder.is_focused(self.element)
    }

    /**
        Gives it the keyboard. What a text field holds is selected then, so typing replaces it,
        unless you [`select`](Self::select) something else. Ask for it once, when something opens,
        and not every time your code runs:

        ```no_run
        # let (mut searching, mut words) = (false, String::new());
        # kroma::run("Search", move |ui| {
        let opens = ui.shortcut("Ctrl+F");
        searching |= opens;
        if searching {
            let mut field = ui.text_field("Search", &mut words);
            if opens {
                field.request_focus();
            }
        }
        # });
        ```
    */
    pub fn request_focus(&mut self) {
        self.builder.request_focus(self.element);
    }

    /// Whether the mouse is over it.
    pub fn hovered(&mut self) -> bool {
        self.builder.is_hovered(self.element)
    }

    /// Whether it is held down.
    pub fn pressed(&mut self) -> bool {
        self.builder.is_pressed(self.element)
    }
}
