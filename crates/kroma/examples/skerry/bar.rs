//! The bar on top, and the line of facts at the bottom.

use kroma::{Color, Length, Painter, Point, Role, State, Style, Ui};

use crate::app::{BAR, PACE, STATUS, Skerry};
use crate::glyph::Sign;
use crate::ink::{BODY, INK, LINE, MAGENTA, MEDIUM, NORMAL, PAPER, QUIET, SEMIBOLD, SMALL};
use crate::land::is_on_sheet;
use crate::parts::{Inside, Side, Type, wash, write};
use crate::route::TOO_STEEP;

const SMALL_BUTTON: f32 = 28.0;
/// The level begins at twelve minutes past five in the morning.
const FIRST_SECOND: f32 = (5 * 3600 + 12 * 60) as f32;

pub fn bar(ui: &mut Ui, skerry: &mut Skerry, is_narrow: bool) {
    ui.row(|ui| {
        let changes = skerry.changes();
        ui.custom(Role::Heading, "north_shore.map")
            .size(122.0, BAR)
            .draw(|paint: &mut Painter, title: &State| {
                let at = Point::new(title.area.x + 14.0, title.area.center().y);
                let letters = Type::new(15.0, SEMIBOLD);
                write(paint, at, "north_shore.map", letters, INK, Side::Left);
            });
        if sign_button(ui, "Undo", Sign::Undo, changes > 0) {
            skerry.undo();
        }
        if sign_button(ui, "Redo", Sign::Redo, skerry.can_redo()) {
            skerry.redo();
        }
        if changes > 0 && !is_narrow {
            let words = match changes {
                1 => "1 change".to_owned(),
                more => format!("{more} changes"),
            };
            ui.quiet_text(words).style(Style::new().padding(8.0, 0.0));
        }
        ui.spacer();
        clock(ui, skerry.time, is_narrow);
        if play_button(ui, skerry.is_playing()) {
            skerry.play_or_stop();
        }
        ui.custom(Role::Group, "")
            .size(8.0, 1.0)
            .draw(|_: &mut Painter, _: &State| ());
    })
    .gap(2.0)
    .style(Style::new().fill(PAPER))
    .width(Length::Fill(1.0))
    .height(BAR);
    line_below(ui);
}

fn line_below(ui: &mut Ui) {
    let width = ui.window_size().width;
    ui.at(0.0, BAR - 1.0, |ui| {
        ui.custom(Role::Group, "")
            .size(width, 1.0)
            .draw(|paint: &mut Painter, line: &State| paint.rect(line.area, LINE));
    });
}

fn clock(ui: &mut Ui, time: f32, is_narrow: bool) {
    let second = (FIRST_SECOND + time) as u32;
    let words = format!(
        "{:02}:{:02}:{:02}",
        second / 3600 % 24,
        second / 60 % 60,
        second % 60
    );
    ui.custom(Role::Text, format!("Time in the level: {words}"))
        .size(if is_narrow { 74.0 } else { 122.0 }, BAR)
        .draw(move |paint: &mut Painter, clock: &State| {
            let middle = clock.area.center().y;
            let mut right = clock.area.right() - 12.0;
            // Each digit has a place of its own, or the others would jump while it runs.
            const DIGIT: f32 = 7.6;
            const COLON: f32 = 4.2;
            let mut buffer = [0; 4];
            for letter in words.chars().rev() {
                let width = if letter == ':' { COLON } else { DIGIT };
                let at = Point::new(right - width / 2.0, middle);
                let letter = letter.encode_utf8(&mut buffer);
                write(
                    paint,
                    at,
                    letter,
                    Type::new(15.0, MEDIUM),
                    INK,
                    Side::Middle,
                );
                right -= width;
            }
            if !is_narrow {
                let words = format!("{PACE:.0}x");
                let at = Point::new(right - 8.0, middle + 0.5);
                write(
                    paint,
                    at,
                    &words,
                    Type::new(SMALL, NORMAL),
                    QUIET,
                    Side::Right,
                );
            }
        });
}

fn play_button(ui: &mut Ui, is_playing: bool) -> bool {
    let (words, sign) = if is_playing {
        ("Stop", Sign::Stop)
    } else {
        ("Play", Sign::Play)
    };
    ui.custom(Role::Button, words)
        .size(74.0, SMALL_BUTTON)
        .draw(move |paint: &mut Painter, button: &State| {
            let resting = if is_playing { MAGENTA } else { INK };
            let lit = resting.mix(PAPER, 0.16 * button.hover_amount);
            let color = lit.mix(resting.mix(kroma::BLACK, 0.35), button.press_amount);
            paint.rounded(button.area, 3.0, color);
            let middle = button.area.center();
            sign.draw(paint, Point::new(middle.x - 17.0, middle.y), PAPER);
            let at = Point::new(middle.x - 5.0, middle.y);
            write(
                paint,
                at,
                words,
                Type::new(14.0, SEMIBOLD),
                PAPER,
                Side::Left,
            );
        })
        .clicked()
}

fn sign_button(ui: &mut Ui, label: &str, sign: Sign, can_be_used: bool) -> bool {
    ui.custom(Role::Button, label)
        .size(SMALL_BUTTON, SMALL_BUTTON)
        .draw(move |paint: &mut Painter, button: &State| {
            paint.rounded(button.area, 3.0, wash(button));
            sign.draw(paint, button.area.center(), sign_color(can_be_used));
        })
        .disabled(!can_be_used)
        .clicked()
}

fn sign_color(can_be_used: bool) -> Color {
    if can_be_used { INK } else { QUIET.alpha(0.38) }
}

/// What is under the mouse, how much there is, and the zoom.
pub fn status(ui: &mut Ui, skerry: &mut Skerry, is_narrow: bool) {
    ui.row(|ui| {
        let words = place_words(skerry, is_narrow);
        ui.custom(Role::Text, &words)
            .size(Length::Fill(1.0), STATUS)
            .draw(move |paint: &mut Painter, facts: &State| {
                let at = Point::new(facts.area.x + 14.0, facts.area.center().y);
                write(paint, at, &words, Type::new(BODY, NORMAL), INK, Side::Left);
            });
        if !is_narrow {
            let (things, routes) = (skerry.level.things.len(), skerry.level.routes.len());
            let words = format!("{things} things, {routes} routes");
            ui.custom(Role::Text, &words).size(150.0, STATUS).draw(
                move |paint: &mut Painter, facts: &State| {
                    let at = Point::new(facts.area.right() - 14.0, facts.area.center().y);
                    write(
                        paint,
                        at,
                        &words,
                        Type::new(BODY, NORMAL),
                        QUIET,
                        Side::Right,
                    );
                },
            );
        }
        zoom_buttons(ui, skerry);
    })
    .gap(0.0)
    .style(Style::new().fill(PAPER))
    .width(Length::Fill(1.0))
    .height(STATUS);
}

fn place_words(skerry: &Skerry, is_narrow: bool) -> String {
    let Some(mouse) = skerry.mouse else {
        let words = if is_narrow {
            "Drag the sheet to look around."
        } else {
            "Drag the sheet to look around, and turn the wheel to come closer."
        };
        return words.to_owned();
    };
    if !is_on_sheet(mouse) {
        return "Off the sheet".to_owned();
    }
    let height = skerry.land.at(mouse);
    if height < 0.0 {
        return format!("{:.0} m of water", -height);
    }
    let rise = skerry.land.rise(mouse);
    let slope = rise.x.hypot(rise.y).atan().to_degrees();
    let verdict = if slope > TOO_STEEP {
        ", too steep to walk"
    } else {
        ""
    };
    format!("{height:.0} m high, slope {slope:.0}°{verdict}")
}

fn zoom_buttons(ui: &mut Ui, skerry: &mut Skerry) {
    let center = skerry.view.center;
    let words = format!("{:.0}%", skerry.view.zoom * 100.0);
    for (label, sign, larger) in [
        ("Zoom out", Sign::Minus, false),
        ("Zoom in", Sign::Plus, true),
    ] {
        if larger {
            let words = words.clone();
            ui.custom(Role::Text, format!("Zoom {words}"))
                .size(44.0, STATUS)
                .draw(move |paint: &mut Painter, facts: &State| {
                    let letters = Type::new(BODY, NORMAL);
                    write(
                        paint,
                        facts.area.center(),
                        &words,
                        letters,
                        INK,
                        Side::Middle,
                    );
                });
        }
        let can_be_used = skerry.view.can_zoom(larger);
        let button = ui.custom(Role::Button, label).size(STATUS, STATUS);
        if button.clicked() {
            skerry.zoom(larger, center);
        }
        button
            .draw(Inside(move |paint: &mut Painter, button: &State| {
                paint.rect(button.area, wash(button));
                sign.draw(paint, button.area.center(), sign_color(can_be_used));
            }))
            .disabled(!can_be_used);
    }
    ui.custom(Role::Group, "")
        .size(6.0, 1.0)
        .draw(|_: &mut Painter, _: &State| ());
}
