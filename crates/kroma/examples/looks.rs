//! One button, four looks, and a control that didn't exist before.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use kroma::{Color, Painter, Point, Role, State, Style, Theme, Ui, WHITE, rgb};

fn main() -> kroma::Result {
    let theme = Theme::dark().accent(rgb(0xff6b35)).radius(10.0);
    let mut plays = 0;
    let mut volume = 0.6;
    kroma::app("Looks")
        .theme(theme)
        .size(480.0, 250.0)
        .run(move |ui| {
            ui.heading("One button, four looks");
            ui.row(|ui| {
                let mut clicked = ui.main_button("Play").clicked();
                clicked |= ui.button("Play").style(glass()).clicked();
                clicked |= ui.button("Play").look(pixel).clicked();
                clicked |= ui.button("Play").look(neon).spill(32.0).clicked();
                if clicked {
                    plays += 1;
                }
            })
            .gap(24.0);
            ui.quiet_text(format!(
                "Played {plays} times. Click, tap, or use Tab and Space."
            ));
            ui.row(|ui| {
                knob(ui, "Volume", &mut volume);
                ui.text(format!("Volume {:.0} %", volume * 100.0));
            })
            .gap(16.0);
        })
}

/// Level 2: other options for the same drawing.
fn glass() -> Style {
    Style::new()
        .fill(WHITE.alpha(0.12))
        .text(WHITE)
        .border(1.0, WHITE.alpha(0.3))
        .radius(24.0)
        .padding(28.0, 10.0)
        .hovered(|s| s.fill(WHITE.alpha(0.2)))
        .pressed(|s| s.scale(0.96))
}

const INK: Color = rgb(0x1a1423);
const GOLD: Color = rgb(0xffc857);

/// Level 3: a drawing of its own. The button still clicks, focuses and speaks.
fn pixel(paint: &mut Painter, button: &State) {
    let face = button.area.down(if button.pressed { 4.0 } else { 0.0 });
    paint.rect(button.area.down(4.0), INK);
    paint.rect(
        face,
        if button.hovered {
            GOLD.mix(WHITE, 0.3)
        } else {
            GOLD
        },
    );
    paint.text(face, button.label, INK);
}

const PINK: Color = rgb(0xff4fa3);

/// Level 3 again, with a glow that follows the mouse smoothly.
fn neon(paint: &mut Painter, button: &State) {
    let glow = 0.35 + 0.4 * button.hover_amount + 0.25 * button.press_amount;
    let halo = kroma::Shadow {
        color: PINK.alpha(glow),
        drop: 0.0,
        blur: 16.0,
    };
    paint.shadow(button.area, 8.0, halo);
    paint.rounded(button.area, 8.0, rgb(0x160d1a));
    paint.outline(button.area, 8.0, 1.5, PINK);
    paint.text(button.area, button.label, PINK.mix(WHITE, 0.55));
}

const DEGREES_PER_STEP: f32 = 15.0;
const FIRST_STEP: i32 = -9;
const LAST_STEP: i32 = 9;

/// Level 4: a control that Kroma doesn't have.
fn knob(ui: &mut Ui, label: &str, value: &mut f32) {
    let knob = ui
        .custom(Role::Slider, label)
        .size(72.0, 72.0)
        .value(value, 0.0..=1.0);
    *value = (*value + knob.dragged_up() / 200.0).clamp(0.0, 1.0);
    let turned = *value;
    knob.draw(move |paint: &mut Painter, knob: &State| {
        let (center, accent) = (knob.area.center(), knob.theme.accent);
        let around = |step: f32, distance: f32| {
            let angle = (step * DEGREES_PER_STEP - 90.0).to_radians();
            Point::new(
                center.x + angle.cos() * distance,
                center.y + angle.sin() * distance,
            )
        };
        let now = FIRST_STEP as f32 + turned * (LAST_STEP - FIRST_STEP) as f32;
        for step in FIRST_STEP..=LAST_STEP {
            let lit = step as f32 <= now;
            paint.circle(
                around(step as f32, 32.0),
                2.0,
                if lit { accent } else { knob.theme.outline },
            );
        }
        paint.circle(center, 22.0 + knob.hover_amount, knob.theme.control);
        paint.circle(around(now, 14.0), 3.0, accent);
    });
}
