//! 1962: a kitchen radio in cream plastic, with keys on top and a dial of paper.

use kroma::{Area, Color, Painter, Path, Point, Shadow, State, Ui, rgb};

use crate::drawing::{self, NARROW, Sign};
use crate::player::{self, Player, SONGS};

const WALL: Color = rgb(0x2f8c88);
const SHELF: Color = rgb(0xe8dcc0);
const SHELF_EDGE: Color = rgb(0xbfae88);
const BODY: Color = rgb(0xf6edd8);
const BODY_SIDE: Color = rgb(0xd9c9a3);
const HOLE: Color = rgb(0x4a3b2c);
const CORAL: Color = rgb(0xe2553d);
const CORAL_SIDE: Color = rgb(0xa8351f);
const INK: Color = rgb(0x33281f);

const RADIO: Area = Area::new(110.0, 148.0, 660.0, 284.0);
const GRILLE: Point = Point::new(262.0, 290.0);
const GRILLE_RADIUS: f32 = 112.0;
const DIAL: Area = Area::new(414.0, 182.0, 322.0, 136.0);
const KEY: (f32, f32) = (76.0, 26.0);
/// How far the volume knob turns to each side of straight up, in degrees.
const TURN: f32 = 135.0;

pub fn show(ui: &mut Ui, player: &mut Player) {
    player::backdrop(ui, body);
    player::side_by_side(ui, (440.0, RADIO.y - 26.0), 6.0, |ui| {
        player.back_button(ui, KEY, key(Sign::Back));
        let sign = Sign::play(player.is_playing);
        player.play_button(ui, (110.0, KEY.1), key(sign));
        player.next_button(ui, KEY, key(Sign::Next));
    });
    let (song, done) = (player.song, player.done);
    ui.at(DIAL.x, DIAL.y, |ui| {
        player.song_strip(
            ui,
            (DIAL.width, DIAL.height),
            move |paint: &mut Painter, dial: &State| scale(paint, dial, song, done),
        );
    });
    ui.at(DIAL.x, DIAL.bottom() + 16.0, |ui| {
        player::title(
            ui,
            player,
            (220.0, 72.0),
            move |paint: &mut Painter, plate: &State| {
                let song = &SONGS[song];
                let (left, top) = (plate.area.x + 4.0, plate.area.y);
                paint.font(NARROW, |paint| {
                    paint.lettered(25.0, 500.0, |paint| {
                        drawing::write(paint, (left, top + 22.0), song.name, INK, false);
                    });
                    paint.lettered(15.0, 500.0, |paint| {
                        drawing::write(paint, (left, top + 50.0), song.by, CORAL_SIDE, false);
                    });
                });
            },
        );
    });
    ui.at(DIAL.right() - 82.0, DIAL.bottom() + 10.0, |ui| {
        let volume = player.volume;
        player
            .volume_knob(
                ui,
                (82.0, 82.0),
                move |paint: &mut Painter, state: &State| {
                    knob(paint, state, volume);
                },
            )
            .form(Path::circle((41.0, 41.0), 37.0));
    });
}

fn body(paint: &mut Painter, area: Area) {
    paint.rect(area, WALL);
    let shelf = Area::new(
        area.x,
        area.y + RADIO.bottom() + 6.0,
        area.width,
        area.height,
    );
    paint.rect(shelf, SHELF);
    paint.rect(
        Area {
            height: 5.0,
            ..shelf
        },
        SHELF_EDGE,
    );
    paint.moved(area.x, area.y, |paint| {
        let shade = Shadow {
            color: rgb(0x0b2a28).alpha(0.35),
            drop: 14.0,
            blur: 26.0,
        };
        paint.shadow(RADIO, 46.0, shade);
        for foot in [RADIO.x + 70.0, RADIO.right() - 110.0] {
            paint.rounded(Area::new(foot, RADIO.bottom() - 6.0, 40.0, 13.0), 4.0, HOLE);
        }
        paint.rounded(RADIO, 46.0, BODY_SIDE);
        let front = Area {
            height: RADIO.height - 9.0,
            ..RADIO
        };
        paint.rounded(front, 44.0, BODY);
        grille(paint);
    });
}

/// Rings of holes, more of them the further out they are.
fn grille(paint: &mut Painter) {
    const RINGS: usize = 8;
    paint.circle(GRILLE, GRILLE_RADIUS + 12.0, BODY_SIDE.mix(BODY, 0.45));
    for ring in 0..RINGS {
        let radius = GRILLE_RADIUS * ring as f32 / (RINGS - 1) as f32;
        let holes = if ring == 0 { 1 } else { ring * 6 };
        for hole in 0..holes {
            let angle = (hole as f32 / holes as f32 * 360.0).to_radians();
            let at = (
                GRILLE.x + radius * angle.cos(),
                GRILLE.y + radius * angle.sin(),
            );
            paint.circle(at, 5.0, HOLE);
        }
    }
}

/// A key that stands on top of the radio and goes down into it.
fn key(sign: Sign) -> impl kroma::Look {
    move |paint: &mut Painter, key: &State| {
        const DEEP: f32 = 12.0;
        // The part of it that is always inside the radio.
        const HIDDEN: f32 = 14.0;
        let area = Area {
            height: key.area.height + HIDDEN,
            ..key.area
        }
        .down(DEEP * key.press_amount);
        paint.clipped(key.area, 0.0, |paint| {
            paint.rounded(area, 7.0, CORAL_SIDE);
            let top = Area {
                height: area.height - 3.0,
                ..area
            }
            .shrink(1.0);
            let face = CORAL.mix(rgb(0xffa48f), 0.35 * key.hover_amount);
            paint.rounded(top, 6.0, face);
            let center = Point::new(area.center().x, area.y + 13.5);
            sign.draw(paint, center, 11.0, BODY);
        });
    }
}

/// The songs on a paper scale, and a needle that crosses it while one of them plays.
fn scale(paint: &mut Painter, dial: &State, song: usize, done: f32) {
    let area = dial.area;
    paint.rounded(area, 16.0, INK);
    let paper = area.shrink(6.0);
    paint.rounded(paper, 11.0, rgb(0xfff8e4));
    let ruler = paper.y + 78.0;
    let (left, width) = (paper.x + 16.0, paper.width - 32.0);
    let seconds = SONGS[song].seconds;
    for tick in 0..=(seconds / 10.0) as usize {
        let x = left + width * (tick as f32 * 10.0 / seconds);
        let is_minute = tick.is_multiple_of(6);
        let height = if is_minute { 24.0 } else { 12.0 };
        paint.rect(Area::new(x - 0.75, ruler - height, 1.5, height), INK);
        if is_minute {
            let words = format!("{}", tick / 6);
            paint.font(NARROW, |paint| {
                paint.lettered(20.0, 500.0, |paint| {
                    drawing::write(paint, (x, ruler - 42.0), &words, INK, true);
                });
            });
        }
    }
    paint.rect(Area::new(left, ruler, width, 2.0), INK);
    paint.font(NARROW, |paint| {
        paint.lettered(13.0, 500.0, |paint| {
            drawing::write(paint, (left, ruler + 21.0), "MINUTES", CORAL_SIDE, false);
        });
    });
    // The songs are the stations: one mark each, and the one that is on is filled.
    for station in 0..SONGS.len() {
        let at = (
            left + width - 14.0 * (SONGS.len() - station) as f32 + 9.0,
            ruler + 21.0,
        );
        paint.circle(at, 5.0, CORAL_SIDE);
        if station != song {
            paint.circle(at, 3.5, rgb(0xfff8e4));
        }
    }
    let needle = left + width * done;
    paint.rect(
        Area::new(needle - 1.5, paper.y + 5.0, 3.0, paper.height - 10.0),
        CORAL,
    );
}

fn knob(paint: &mut Painter, knob: &State, volume: f32) {
    let center = knob.area.center();
    let radius = knob.area.width / 2.0 - 7.0;
    for step in 0..=10 {
        let angle = (-90.0 - TURN + 2.0 * TURN * step as f32 / 10.0).to_radians();
        let at = (
            center.x + (radius + 6.0) * angle.cos(),
            center.y + (radius + 6.0) * angle.sin(),
        );
        paint.circle(at, 1.5, INK);
    }
    let turned = -TURN + 2.0 * TURN * volume;
    paint.circle((center.x, center.y + 3.0), radius, CORAL_SIDE);
    paint.turned(turned, center, |paint| {
        let ridges = Path::regular(center, radius, 24);
        paint.fill(&ridges, CORAL.mix(rgb(0xffa48f), 0.35 * knob.hover_amount));
        paint.circle(center, radius - 9.0, BODY);
        let mark = Area::new(center.x - 2.0, center.y - radius + 11.0, 4.0, 13.0);
        paint.rounded(mark, 2.0, INK);
    });
}
