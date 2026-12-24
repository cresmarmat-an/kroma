//! The strip of tools on the left.

use kroma::{Area, Length, Painter, Path, Point, Role, State, Ui};

use crate::app::{Skerry, TOOLS, Tool};
use crate::glyph::Sign;
use crate::ink::{INK, LINE, MAGENTA, NORMAL, PAPER, QUIET, SMALL};
use crate::land::Brush;
use crate::parts::{Side, Type, wash, write};

const ALL: [(Tool, Sign, &str); 5] = [
    (Tool::Pick, Sign::Arrow, "Pick and move"),
    (Tool::Corner, Sign::Corner, "Add corners to a route"),
    (Tool::Land(Brush::Raise), Sign::Raise, "Raise the land"),
    (Tool::Land(Brush::Lower), Sign::Lower, "Lower the land"),
    (Tool::Land(Brush::Smooth), Sign::Smooth, "Smooth the land"),
];
/// How far the three brushes reach, in metres.
const REACHES: [f32; 3] = [20.0, 40.0, 80.0];
const BUTTON: f32 = 34.0;

pub fn strip(ui: &mut Ui, skerry: &mut Skerry, height: f32) {
    ui.column(|ui| {
        for (tool, sign, label) in ALL {
            // The brushes stand a little apart from the tools for things.
            if tool == Tool::Land(Brush::Raise) {
                divider(ui);
            }
            let is_picked = skerry.tool == tool;
            let button = ui.custom(Role::Button, label).size(BUTTON, BUTTON);
            if button.clicked() {
                skerry.tool = tool;
            }
            button.draw(move |paint: &mut Painter, button: &State| {
                draw_tool(paint, button, sign, is_picked);
            });
        }
        if matches!(skerry.tool, Tool::Land(_)) {
            divider(ui);
            for reach in REACHES {
                let is_picked = skerry.reach == reach;
                let button = ui
                    .custom(Role::Button, format!("Brush of {reach} metres"))
                    .size(BUTTON, BUTTON);
                if button.clicked() {
                    skerry.reach = reach;
                }
                button.draw(move |paint: &mut Painter, button: &State| {
                    draw_reach(paint, button, reach, is_picked);
                });
            }
        }
    })
    .gap(2.0)
    .padding((TOOLS - BUTTON) / 2.0)
    .width(TOOLS)
    .height(height);
}

fn draw_tool(paint: &mut Painter, button: &State, sign: Sign, is_picked: bool) {
    if is_picked {
        paint.rounded(button.area, 3.0, INK);
        sign.draw(paint, button.area.center(), PAPER);
    } else {
        paint.rounded(button.area, 3.0, wash(button));
        let color = QUIET.mix(INK, button.hover_amount);
        sign.draw(paint, button.area.center(), color);
    }
}

/// A ring for how far a brush reaches, with the number of metres in it or beside it.
fn draw_reach(paint: &mut Painter, button: &State, reach: f32, is_picked: bool) {
    paint.rounded(button.area, 3.0, wash(button));
    let color = if is_picked {
        MAGENTA
    } else {
        QUIET.mix(INK, button.hover_amount)
    };
    let radius = 6.0 + reach / 10.0;
    let ring = Path::circle(button.area.center(), radius);
    if is_picked {
        paint.fill(&ring, MAGENTA.alpha(0.10));
    }
    paint.stroke(&ring, if is_picked { 1.8 } else { 1.2 }, color);
    let words = format!("{reach:.0}");
    let size = if reach < 40.0 { 9.5 } else { SMALL };
    let middle = button.area.center();
    write(
        paint,
        middle,
        &words,
        Type::new(size, NORMAL),
        color,
        Side::Middle,
    );
}

fn divider(ui: &mut Ui) {
    ui.custom(Role::Group, "")
        .size(Length::Fill(1.0), 11.0)
        .draw(|paint: &mut Painter, space: &State| {
            let middle = space.area.center();
            let from = Point::new(space.area.x + 5.0, middle.y);
            paint.rect(
                Area::new(from.x, from.y, space.area.width - 10.0, 1.0),
                LINE,
            );
        });
}
