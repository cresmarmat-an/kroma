//! A design without a single plain box: a wheel of odd-shaped buttons, a dial, a honeycomb, a
//! chart and a tilted card that all work with mouse, touch, keyboard and screen readers.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod chart;
mod comb;
mod ticket;
mod wheel;

use kroma::{Color, Fill, Painter, Role, State, Theme, Ui, WHITE, rgb};

const NIGHT: Color = rgb(0x0a0b16);
const INK: Color = rgb(0x171a2e);
const MINT: Color = rgb(0x3df5c4);
const VIOLET: Color = rgb(0x8a5cff);
const ROSE: Color = rgb(0xff4f8b);
const SUN: Color = rgb(0xffb347);

fn main() -> kroma::Result {
    let mut power = 0.68;
    let mut ability = 0;
    let mut cells = [true, false, true, true, false, false, true];
    let mut launches = 0;
    kroma::app("Console")
        .theme(theme())
        .size(960.0, 520.0)
        .run(move |ui| {
            backdrop(ui);
            ui.at(8.0, 16.0, |ui| {
                wheel::wheel(ui, &mut ability, &mut power);
            });
            ui.at(490.0, 14.0, |ui| comb::comb(ui, &mut cells));
            ui.at(480.0, 246.0, |ui| chart::chart(ui, power));
            ui.at(730.0, 40.0, |ui| ticket::ticket(ui, &mut launches));
        })
}

fn theme() -> Theme {
    let mut theme = Theme::dark().accent(MINT);
    theme.background = NIGHT;
    theme
}

/// Light from the top left, over the whole window.
fn backdrop(ui: &mut Ui) {
    let window = ui.window_size();
    let edge = ui.theme().spacing * 3.0;
    ui.at(-edge, -edge, |ui| {
        ui.custom(Role::Group, "Backdrop")
            .size(window.width, window.height)
            .draw(|paint: &mut Painter, backdrop: &State| {
                let glow = |x: f32, y: f32, color: Color| {
                    Fill::outward([
                        (0.0, color),
                        (0.5, color.alpha(0.05)),
                        (1.0, color.alpha(0.0)),
                    ])
                    .centered(x, y)
                };
                paint.rounded(backdrop.area, 0.0, glow(0.2, 0.3, VIOLET.alpha(0.28)));
                paint.rounded(backdrop.area, 0.0, glow(0.9, 0.9, MINT.alpha(0.16)));
            });
    });
}
