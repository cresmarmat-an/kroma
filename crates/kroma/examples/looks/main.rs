/*!
    One music player that was drawn three times. What its buttons and knobs do is written once, in
    `player.rs`. Each of the other files only says where they are and how they look.
*/

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod computer;
mod drawing;
mod hifi;
mod player;
mod radio;

use kroma::{Length, Painter, State, Theme, Ui, WHITE, rgb};

use player::Player;

/// One way to draw the player, and the year that it could be from.
struct Look {
    year: &'static str,
    show: fn(&mut Ui, &mut Player),
}

const LOOKS: [Look; 3] = [
    Look {
        year: "1962",
        show: radio::show,
    },
    Look {
        year: "1979",
        show: hifi::show,
    },
    Look {
        year: "1998",
        show: computer::show,
    },
];

/// How high the bar with the years is.
const YEARS: f32 = 44.0;

fn main() -> kroma::Result {
    let mut player = Player::new();
    let mut chosen = 0;
    let app = kroma::app("Looks")
        .theme(theme())
        .size(drawing::WIDTH, drawing::HEIGHT)
        .min_size(drawing::WIDTH, drawing::HEIGHT);
    drawing::FILES
        .into_iter()
        .fold(app, |app, file| app.add_font(file))
        .run(move |ui| show(ui, &mut player, &mut chosen))
}

fn theme() -> Theme {
    let window = kroma::Style::new().padding(0.0, 0.0);
    Theme::light()
        .accent(rgb(0x1f1a17))
        .control("window", window)
}

fn show(ui: &mut Ui, player: &mut Player, chosen: &mut usize) {
    player.play_on(ui);
    let (across, down) = drawing::corner(ui.window_size());
    ui.column(|ui| {
        ui.at(across, down, |ui| (LOOKS[*chosen].show)(ui, player));
        let years = (across, down + drawing::HEIGHT - YEARS);
        player::side_by_side(ui, years, 0.0, |ui| {
            for (index, look) in LOOKS.iter().enumerate() {
                let is_chosen = index == *chosen;
                let year = ui
                    .button(look.year)
                    .look(move |paint: &mut Painter, year: &State| {
                        label(paint, year, is_chosen);
                    })
                    .width(drawing::WIDTH / LOOKS.len() as f32)
                    .height(YEARS);
                if year.clicked() {
                    *chosen = index;
                }
            }
        });
    })
    .width(Length::Fill(1.0))
    .height(Length::Fill(1.0));
}

/// A year in the black bar at the bottom.
fn label(paint: &mut Painter, year: &State, is_chosen: bool) {
    let ink = rgb(0x1f1a17);
    let paper = rgb(0xf2ead8);
    let shown = if is_chosen {
        1.0
    } else {
        0.16 * year.hover_amount
    };
    paint.rect(year.area, ink.mix(paper, shown));
    let color = if is_chosen {
        ink
    } else {
        paper.mix(WHITE, 0.2)
    };
    if year.focused {
        paint.outline(year.area.shrink(4.0), 2.0, 2.0, color);
    }
    paint.font(drawing::NARROW, |paint| {
        paint.lettered(18.0, 500.0, |paint| {
            paint.text(year.area, year.label, color)
        });
    });
}
