//! How a control is drawn, kept apart from what it does.

use crate::edit::Shown;
use crate::geometry::{Area, Insets, Point};
use crate::paint::{Painter, TextPlace};
use crate::rich::Highlighter;
use crate::semantics::Value;
use crate::style::Visual;
use crate::theme::Theme;

/// What a look can know about the control it draws.
#[derive(Clone, Copy)]
#[non_exhaustive]
pub struct State<'a> {
    /// Where the control is.
    pub area: Area,
    /// Space the style asks for between the edge and the content.
    pub padding: Insets,
    /// The control's text.
    pub label: &'a str,
    /// Whether a mouse is over it.
    pub hovered: bool,
    /// Whether it is held down.
    pub pressed: bool,
    /// Whether the keyboard is on it, and the user is using the keyboard.
    pub focused: bool,
    /// Whether it can't be used right now.
    pub disabled: bool,
    /// Whether it is on, for controls that can be.
    pub on: bool,
    /// Its number, for controls that have one.
    pub value: Option<Value>,
    /// What it shows if it is a text field. [`Painter::field`] draws that.
    pub field: Option<Field<'a>>,
    /**
        Whether to draw a caret, if the control takes in typing with
        `Custom::typed`. It blinks, and is off while the control or the window doesn't have the
        keyboard.
    */
    pub caret_shows: bool,
    /// How far into being hovered it is, from 0 to 1. This one moves smoothly.
    pub hover_amount: f32,
    /// How far into being pressed it is, from 0 to 1. This one moves smoothly.
    pub press_amount: f32,
    /// How far into being on it is, from 0 to 1. This one moves smoothly.
    pub on_amount: f32,
    /// The finished style, with hover and press already blended in.
    pub style: &'a Visual,
    /// The theme around the control.
    pub theme: &'a Theme,
}

/// What a text field shows right now.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct Field<'a> {
    pub(crate) shown: &'a Shown,
    /// How far text that is too long has moved to the left and up.
    pub(crate) moved: Point,
    /// Whether the user is in the field, so its selection shows.
    pub(crate) edited: bool,
    /// Whether the caret isn't blinked away right now.
    pub(crate) caret_shows: bool,
    /// The colors of the text, if the app gives it some.
    pub(crate) highlighter: Option<&'a Highlighter>,
}

impl<'a> Field<'a> {
    /// The text, or a dot for each letter of a secret.
    pub fn text(&self) -> &'a str {
        &self.shown.text
    }

    /// What an empty field says about what belongs in it.
    pub fn hint(&self) -> &'a str {
        &self.shown.hint
    }
}

impl State<'_> {
    /// The area inside the padding.
    pub fn content(&self) -> Area {
        self.area.inset(self.padding)
    }
}

/**
    Draws a control. Any function that takes a painter and a state is one. Clicks, keyboard, focus
    and the screen reader keep working whatever it draws.
*/
pub trait Look: 'static {
    /// Draws the control in its present state.
    fn draw(&self, paint: &mut Painter, state: &State);

    /**
        How far outside its area the look may draw, in logical pixels. Anything further out is cut
        off. The layout never makes room for it.
    */
    fn spill(&self, state: &State) -> f32 {
        state.style.shadow.reach().max(DEFAULT_SPILL)
    }

    /// Whether the look shows keyboard focus by itself. If not, Kroma draws a ring around it.
    fn draws_focus(&self) -> bool {
        false
    }
}

/// Room for small effects such as a button's lower edge, without having to ask.
const DEFAULT_SPILL: f32 = 8.0;

impl<F: Fn(&mut Painter, &State) + 'static> Look for F {
    fn draw(&self, paint: &mut Painter, state: &State) {
        self(paint, state);
    }
}

/// The look of plain text: the background if there is one, then the words from the top left.
pub fn text_look(paint: &mut Painter, state: &State) {
    paint.panel(state.area, state.style);
    paint.text_at(
        state.content(),
        state.label,
        state.style.text,
        TextPlace::Start,
    );
}

/// The look of a link among other words, which draw its letters. It only adds the line below.
pub struct PartLook;

impl Look for PartLook {
    fn draw(&self, paint: &mut Painter, state: &State) {
        let color = state.style.text;
        let amount = QUIET_LINE + (1.0 - QUIET_LINE) * state.hover_amount;
        let at = Point::new(state.area.x, state.area.y);
        paint.part_line(at, color.alpha(color.opacity * amount));
        if state.focused {
            paint.part_ring(at, state.theme.accent);
        }
    }

    fn draws_focus(&self) -> bool {
        true
    }
}

/// How much of the line below a link shows while the mouse isn't on it.
const QUIET_LINE: f32 = 0.35;

/// The look of words that stay on one line, and are cut off if there isn't enough room.
pub fn line_look(paint: &mut Painter, state: &State) {
    let color = state.style.text;
    paint.text_at(state.content(), state.label, color, TextPlace::Line);
}

/// The look of a labeled control: the background, then the words in the middle.
pub fn label_look(paint: &mut Painter, state: &State) {
    paint.panel(state.area, state.style);
    paint.text(state.content(), state.label, state.style.text);
}

/// The look of a text field: the background, the text, and an edge that shows where typing goes.
pub struct FieldLook;

impl Look for FieldLook {
    fn draw(&self, paint: &mut Painter, state: &State) {
        paint.panel(state.area, state.style);
        paint.field(state);
        if state.focused {
            paint.outline(
                state.area,
                state.style.radius,
                FIELD_EDGE,
                state.theme.accent,
            );
        }
    }

    fn draws_focus(&self) -> bool {
        true
    }
}

/// The edge of a text field that has the keyboard, in logical pixels.
const FIELD_EDGE: f32 = 2.0;

/// The look of the handle that shows how far something is scrolled. It gets wider for the mouse.
pub fn scroll_bar_look(paint: &mut Painter, handle: &State) {
    let thinner = SCROLL_BAR_GROWTH * (1.0 - handle.hover_amount.max(handle.press_amount));
    let area = handle.area.shrink(thinner);
    let radius = area.width.min(area.height) / 2.0;
    paint.rounded(area, radius, &handle.style.fill);
}

/// How much each side of the handle grows under the mouse, in logical pixels.
const SCROLL_BAR_GROWTH: f32 = 1.0;

/// The look of something that only holds other elements.
pub fn panel_look(paint: &mut Painter, state: &State) {
    paint.panel(state.area, state.style);
}
