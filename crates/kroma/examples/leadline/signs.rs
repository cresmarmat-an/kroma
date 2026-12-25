//! The four signs above the photo. Each switches something, and says what when it is pointed at.

use std::rc::Rc;

use kroma::{Area, Painter, Path, Role, State, Ui};

use crate::art::brush::at;
use crate::art::icon::{self, Icon};
use crate::ink::{CARD, CLOUD, INK, MEDIUM, Side, WHITE, YELLOW, write};
use crate::layout::{GAP, LIP, SCENE_AREA};
use crate::sheet::{Sheet, on, press};

const FIRST: f32 = 758.0;
const APART: f32 = 50.0;
const LEVEL: f32 = 39.0;
const REACH: f32 = 21.0;

pub struct Signs<'a> {
    pub waves: &'a mut bool,
    pub torch: &'a mut bool,
    pub credits: &'a mut bool,
    /// Whether the big button is somewhere else than at home.
    pub is_away: bool,
}

/// Adds the signs. Returns whether the big button is called home.
pub fn add(ui: &mut Ui, sheet: &Rc<Sheet>, signs: Signs) -> bool {
    let words = if *signs.waves {
        "Still the water"
    } else {
        "Let it swell"
    };
    switch(ui, sheet, 0, (Icon::Waves, "Waves", words), signs.waves);
    let words = if *signs.torch {
        "Torch off"
    } else {
        "Torch on"
    };
    switch(ui, sheet, 1, (Icon::Torch, "Torch", words), signs.torch);
    let (area, form) = place(sheet, 2);
    let is_away = signs.is_away;
    let called = press(
        ui,
        sheet,
        "Put the button back",
        (area, &form),
        move |paint, _, state| {
            let color = if is_away { CLOUD } else { CLOUD.alpha(0.38) };
            let words = if is_away {
                "Put the button back"
            } else {
                "The button is in its place"
            };
            draw(
                paint,
                2,
                Icon::Home,
                color.mix(WHITE, state.hover_amount),
                words,
                state,
            );
        },
    );
    let words = if *signs.credits {
        "Hide the credits"
    } else {
        "Who took the photos"
    };
    switch(
        ui,
        sheet,
        3,
        (Icon::Credits, "Photo credits", words),
        signs.credits,
    );
    called
}

fn place(sheet: &Sheet, index: usize) -> (Area, Path) {
    let x = FIRST + index as f32 * APART;
    let area = Area::new(x - REACH, LEVEL - REACH, REACH * 2.0, REACH * 2.0);
    (
        area,
        Path::circle((x, LEVEL), REACH).cut(&sheet.buoy, GAP, LIP),
    )
}

fn switch(
    ui: &mut Ui,
    sheet: &Rc<Sheet>,
    index: usize,
    (icon, label, words): (Icon, &str, &'static str),
    is_on: &mut bool,
) {
    let (area, form) = place(sheet, index);
    ui.at(area.x, area.y, |ui| {
        ui.custom(Role::Switch, label)
            .size(area.width, area.height)
            .toggles(is_on)
            .draw(on(sheet, move |paint, _, state| {
                let color = CLOUD
                    .mix(YELLOW, state.on_amount)
                    .mix(WHITE, 0.4 * state.hover_amount);
                draw(paint, index, icon, color, words, state);
            }))
            .form(form.moved(-area.x, -area.y))
            .spill(140.0);
    });
}

fn draw(
    paint: &mut Painter,
    index: usize,
    icon: Icon,
    color: kroma::Color,
    words: &str,
    state: &State,
) {
    let middle = at(FIRST + index as f32 * APART, LEVEL);
    let size = 21.0 * (1.0 + 0.06 * state.hover_amount - 0.08 * state.press_amount);
    paint.circle(middle, REACH, WHITE.alpha(0.08 * state.hover_amount));
    icon::draw(paint, icon, middle, size, color);
    let shown = state
        .hover_amount
        .max(if state.focused { 1.0 } else { 0.0 });
    if shown > 0.0 {
        paint.faded(shown, |paint| label(paint, middle.x, words));
    }
}

/// A white label below a sign.
fn label(paint: &mut Painter, x: f32, words: &str) {
    let mut width = 0.0;
    paint.lettered(12.0, MEDIUM, |paint| width = paint.text_size(words).width);
    let width = width + 22.0;
    // It stays on the photo, so it never lies across two panels.
    let left = (x - width / 2.0).min(SCENE_AREA.right() - GAP - width);
    let tag = Area::new(left, LEVEL + 31.0, width, 26.0);
    paint.fill(&Path::rounded(tag, [13.0; 4]), CARD);
    write(
        paint,
        (tag.center().x, tag.center().y),
        words,
        (12.0, MEDIUM),
        INK,
        Side::Middle,
    );
}
