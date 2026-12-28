//! A control that an app makes up itself.

use std::ops::RangeInclusive;
use std::rc::Rc;

use kroma_core::builder::{Builder, ElementRef};
use kroma_core::element::Element;
use kroma_core::geometry::{Area, Point};
use kroma_core::input::Sense;
use kroma_core::layout::Length;
use kroma_core::look::Look;
use kroma_core::semantics::{Role, Value};
use kroma_core::typing::{Selection, Typing};

use super::Response;
use super::slider::{KEY_STEP, adjust};
use crate::Ui;

/// A control under construction. Finish it with [`Custom::draw`].
pub struct Custom<'a, 'b> {
    builder: &'a mut Builder<'b>,
    element: ElementRef,
}

impl<'b> Ui<'_, 'b> {
    /**
        Starts a control of your own. What it is and what it is called are required, because a
        screen reader can't work them out from a drawing. Buttons and switches react to clicks and
        the keyboard, sliders to dragging and the arrow keys, and the rest to nothing.
    */
    pub fn custom(&mut self, role: Role, label: impl AsRef<str>) -> Custom<'_, 'b> {
        let sense = match role {
            Role::Button
            | Role::Switch
            | Role::CheckBox
            | Role::RadioButton
            | Role::ComboBox
            | Role::MenuItem
            | Role::Option
            | Role::Tab
            | Role::ColumnHeader
            | Role::TreeItem
            | Role::Link => Sense::Click,
            Role::Slider => Sense::Drag,
            _ => Sense::Nothing,
        };
        let element = self.builder.add(Element {
            sense,
            ..Element::new("custom", role, label.as_ref())
        });
        Custom {
            builder: self.builder,
            element,
        }
    }
}

impl<'a, 'b> Custom<'a, 'b> {
    /// Sets how large it is. Plain numbers are in logical pixels.
    pub fn size(self, width: impl Into<Length>, height: impl Into<Length>) -> Self {
        self.builder.relayout(self.element, |layout| {
            (layout.width, layout.height) = (width.into(), height.into());
        });
        self
    }

    /// Ties it to a number, which the arrow keys and screen readers can then change.
    pub fn value(self, value: &mut f32, range: RangeInclusive<f32>) -> Self {
        let limits = Value {
            now: *value,
            min: *range.start(),
            max: *range.end(),
        };
        let interaction = self.builder.interaction(self.element);
        *value = adjust(limits, interaction.set, interaction.steps * KEY_STEP);
        self.builder.set_value(
            self.element,
            Value {
                now: *value,
                ..limits
            },
        );
        self
    }

    /// Ties it to something that is on or off, which a click then switches.
    pub fn toggles(self, on: &mut bool) -> Self {
        if self.clicked() {
            *on = !*on;
        }
        self.builder.set_on(self.element, *on);
        self
    }

    /// Whether it was clicked, tapped, or activated by keyboard or screen reader.
    pub fn clicked(&self) -> bool {
        self.builder.interaction(self.element).clicks > 0
    }

    /// How far it was dragged upwards since the last frame, in logical pixels.
    pub fn dragged_up(&self) -> f32 {
        -self.builder.interaction(self.element).dragged.y
    }

    /// How far it was dragged to the right since the last frame, in logical pixels.
    pub fn dragged_across(&self) -> f32 {
        self.builder.interaction(self.element).dragged.x
    }

    /**
        Where a pointer holds it down, measured from its top left corner. A quick click or tap
        shows here too, even if it is over before your code runs.
    */
    pub fn held_at(&mut self) -> Option<Point> {
        self.builder.held_at(self.element)
    }

    /**
        Where the mouse is over it, measured from its top left corner. The app's code then runs
        whenever the mouse moves there. Fingers don't hover.
    */
    pub fn hovered_at(&mut self) -> Option<Point> {
        self.builder.hovered_at(self.element)
    }

    /**
        How far the wheel or a touchpad scrolled over it since the last frame, in logical pixels.
        Down is positive. Whatever it is in doesn't scroll then.
    */
    pub fn scrolled(&mut self) -> f32 {
        self.scrolled_2d().y
    }

    /**
        The same with the way across, as for a drawing that two fingers on a touchpad move in any
        direction. Down and right are positive. To zoom while Ctrl is held, ask
        [`Ui::modifiers`](crate::Ui::modifiers) too.
    */
    pub fn scrolled_2d(&mut self) -> Point {
        self.builder.scrolled(self.element)
    }

    /**
        How far it was dragged with the middle mouse button since the last frame, in logical
        pixels, as to look at another part of a drawing. It has to react to something, so make it
        [`Custom::draggable`] if its role isn't one that does.
    */
    pub fn middle_dragged(&self) -> Point {
        self.builder.interaction(self.element).middle_dragged
    }

    /// Lets it be dragged, whatever its role is, as for a map or a drawing.
    pub fn draggable(self) -> Self {
        self.builder.set_sense(self.element, Sense::Drag);
        self
    }

    /**
        Lets it be moved around by a pointer or the arrow keys, for example over a table. It can
        still be clicked: a press that goes nowhere is a click.
    */
    pub fn movable(self) -> Self {
        self.builder.set_sense(self.element, Sense::Move);
        self
    }

    /// How far it was moved since the last frame, in logical pixels, if it is [`Custom::movable`].
    pub fn moved(&self) -> Point {
        let interaction = self.builder.interaction(self.element);
        Point::new(
            interaction.dragged.x + interaction.nudged.x,
            interaction.dragged.y + interaction.nudged.y,
        )
    }

    /// Whether the Home key asks for it to go back to its first place.
    pub fn sent_home(&self) -> bool {
        self.builder.interaction(self.element).set == Some(f32::NEG_INFINITY)
    }

    /**
        Lets the control take in typing, and says what was typed since your code ran last. Ask
        every time: what comes while nobody asks is gone. The control then gets the keyboard when
        it is clicked, tapped or reached with Tab, and phones open their keyboard for it. It can be
        dragged on too, so [`Custom::held_at`] can select with the mouse.

        ```no_run
        use kroma::{Key, Painter, Role, State, TextPlace, Typing};

        let mut name = String::new();
        kroma::run("Name", move |ui| {
            let mut control = ui.custom(Role::TextField, "Name").size(200.0, 32.0);
            for typing in control.typed() {
                match typing {
                    Typing::Text(letters) | Typing::Pasted(letters) => name.push_str(&letters),
                    Typing::Key(Key::Backspace, _) => drop(name.pop()),
                    _ => {}
                }
            }
            let words = name.clone();
            let end = name.len();
            control.written(name.as_str(), end..end).draw(move |paint: &mut Painter, state: &State| {
                paint.text_at(state.area, &words, state.theme.text, TextPlace::Start);
            });
        })
        # .unwrap();
        ```
    */
    pub fn typed(&mut self) -> Vec<Typing> {
        self.builder.typed(self.element)
    }

    /**
        Hands the Tab key to [`Custom::typed`], where it would lead to the next control otherwise.
        Someone without a mouse can still leave: right after Escape, Tab leads on again, and Shift
        with Tab leads back. Say so where they can read it, as few people know.
    */
    pub fn takes_tab(self, takes_tab: bool) -> Self {
        self.builder.set_takes_tab(self.element, takes_tab);
        self
    }

    /**
        Says where the caret is that you draw, from the control's top left corner. The system puts
        the list of words of a Chinese or Japanese keyboard next to it. [`State::caret_shows`] tells
        your drawing when to show it.

        [`State::caret_shows`]: crate::State::caret_shows
    */
    pub fn caret(self, caret: Area) -> Self {
        self.builder.set_caret(self.element, caret);
        self
    }

    /**
        Tells screen readers what is written in the control, what is selected and where the caret
        is. They then read letters, words and lines as the caret moves. Leave out what is still
        being composed. They can also move the caret, which comes as [`Typing::Select`] and only
        if you ask for [`Custom::typed`]. The role has to be [`Role::TextField`] or
        [`Role::TextArea`], as other controls have no caret.
    */
    pub fn written(self, text: impl Into<Rc<str>>, selection: impl Into<Selection>) -> Self {
        self.builder
            .set_written(self.element, text.into(), selection.into());
        self
    }

    /// Finishes the control with the way it is drawn.
    pub fn draw(self, look: impl Look) -> Response<'a, 'b> {
        Response {
            builder: self.builder,
            element: self.element,
        }
        .look(look)
    }
}
