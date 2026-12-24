//! The checks for a phone: several fingers at once, and the keyboard's own suggestions.

mod keyboard;
mod pads;

use std::time::Duration;

use kroma::{AndroidApp, Length, Painter, Role, State, TextPlace, Ui};

use crate::counter;
use keyboard::Typed;

/// How often to look for new letters. Kroma's real text field will be told instead.
const LOOK_AGAIN: Duration = Duration::from_millis(50);
const FIELD_HEIGHT: f32 = 96.0;
const FIELD_PADDING: f32 = 12.0;
const HINT: &str = "Tap here and type";

pub(crate) struct Phone {
    android: AndroidApp,
    count: i32,
    most_held: usize,
    trouble: Option<String>,
}

impl Phone {
    pub fn new(android: AndroidApp) -> Self {
        Self {
            android,
            count: 0,
            most_held: 0,
            trouble: None,
        }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        self.typing(ui);
        ui.text("2. Hold all four at once");
        let held = pads::pads(ui);
        self.most_held = self.most_held.max(held);
        ui.quiet_text(format!(
            "Held now: {held}. Most at once: {}.",
            self.most_held
        ));
        ui.text("3. Two looks, one counter");
        counter::counter(ui, &mut self.count);
        ui.wake_after(LOOK_AGAIN);
    }

    /// The field at the top, where the keyboard can't cover it.
    fn typing(&mut self, ui: &mut Ui) {
        ui.text("1. Type a sentence and pick a suggestion");
        let typed = keyboard::typed();
        let field = ui
            .custom(Role::Button, HINT)
            .size(Length::Fill(1.0), FIELD_HEIGHT);
        let tapped = field.clicked();
        field.draw(move |paint: &mut Painter, field: &State| draw_field(paint, field, &typed));
        if tapped && let Err(error) = keyboard::open(&self.android) {
            self.trouble = Some(format!("The keyboard didn't open: {error}"));
        }
        if let Some(trouble) = &self.trouble {
            ui.quiet_text(trouble);
        }
    }
}

fn draw_field(paint: &mut Painter, field: &State, typed: &Typed) {
    let theme = field.theme;
    paint.rounded(field.area, theme.radius, theme.surface);
    paint.outline(field.area, theme.radius, 1.0, theme.outline);
    let inside = field.area.shrink(FIELD_PADDING);
    if typed.text.is_empty() {
        paint.text_at(inside, HINT, theme.text_quiet, TextPlace::Start);
        return;
    }
    // The part the keyboard may still change stands between brackets.
    let (before, rest) = typed.text.split_at(typed.unsure.start);
    let (unsure, after) = rest.split_at(typed.unsure.len());
    let words = if unsure.is_empty() {
        typed.text.clone()
    } else {
        format!("{before}[{unsure}]{after}")
    };
    paint.text_at(inside, &words, theme.text, TextPlace::Start);
}
