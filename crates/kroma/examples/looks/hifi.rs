//! 1979: a receiver in aluminum and walnut, with two lit meters and a heavy knob.

use kroma::{Area, Color, Fill, Painter, Path, Point, Shadow, State, Stroke, Ui, rgb};

use crate::drawing::{self, NARROW, Sign};
use crate::player::{self, Player, SONGS};

const ROOM: Color = rgb(0x6e6a4f);
const WALNUT: Color = rgb(0x6d4226);
const GRAIN: Color = rgb(0x4c2b16);
const METAL: Color = rgb(0xd9d7d0);
const METAL_DARK: Color = rgb(0x8f8d86);
const ENGRAVED: Color = rgb(0x3b3a37);
const GLASS: Color = rgb(0x17201c);
const LIT: Color = rgb(0xf7dc93);
const NEEDLE: Color = rgb(0xc8371f);
const LAMP: Color = rgb(0x9fe0b8);

const CASE: Area = Area::new(60.0, 96.0, 760.0, 340.0);
const FACE: Area = Area::new(84.0, 108.0, 712.0, 316.0);
const TUNER: Area = Area::new(112.0, 134.0, 448.0, 92.0);
const METERS: [f32; 2] = [112.0, 342.0];
const METER: (f32, f32) = (218.0, 124.0);
const TURN: f32 = 140.0;

pub fn show(ui: &mut Ui, player: &mut Player) {
    player::backdrop(ui, case);
    let (song, done) = (player.song, player.done);
    ui.at(TUNER.x, TUNER.y, |ui| {
        player.song_strip(
            ui,
            (TUNER.width, TUNER.height),
            move |paint: &mut Painter, tuner: &State| scale(paint, tuner, song, done),
        );
    });
    for (side, x) in METERS.into_iter().enumerate() {
        let level = player.loudness(side);
        let name = ["Left", "Right"][side];
        ui.at(x, 250.0, |ui| {
            ui.custom(kroma::Role::Image, format!("{name} meter"))
                .size(METER.0, METER.1)
                .draw(move |paint: &mut Painter, state: &State| meter(paint, state.area, level));
        });
    }
    ui.at(596.0, 128.0, |ui| {
        let volume = player.volume;
        player
            .volume_knob(
                ui,
                (172.0, 172.0),
                move |paint: &mut Painter, state: &State| {
                    knob(paint, state, volume);
                },
            )
            .form(Path::circle((86.0, 86.0), 64.0));
    });
    player::side_by_side(ui, (597.0, 350.0), 10.0, |ui| {
        const KEY: (f32, f32) = (50.0, 44.0);
        player.back_button(ui, KEY, key(Sign::Back, false));
        let sign = Sign::play(player.is_playing);
        player.play_button(ui, KEY, key(sign, player.is_playing));
        player.next_button(ui, KEY, key(Sign::Next, false));
    });
}

fn case(paint: &mut Painter, area: Area) {
    paint.rect(area, ROOM);
    let table = Area::new(
        area.x,
        area.y + CASE.bottom() - 8.0,
        area.width,
        area.height,
    );
    paint.rect(table, rgb(0x57533d));
    paint.moved(area.x, area.y, |paint| {
        let shade = Shadow {
            color: rgb(0x14120a).alpha(0.5),
            drop: 10.0,
            blur: 22.0,
        };
        paint.shadow(CASE, 6.0, shade);
        paint.rounded(CASE, 5.0, WALNUT);
        paint.clipped(CASE, 5.0, grain);
        paint.rounded(FACE, 2.0, METAL);
        paint.clipped(FACE, 2.0, brushed);
        paint.outline(FACE, 2.0, 1.0, METAL_DARK);
        for x in [FACE.x + 13.0, FACE.right() - 13.0] {
            for y in [FACE.y + 13.0, FACE.bottom() - 13.0] {
                screw(paint, Point::new(x, y));
            }
        }
        paint.font(NARROW, |paint| {
            paint.lettered(12.0, 500.0, |paint| {
                drawing::write(paint, (682.0, 316.0), "VOLUME", ENGRAVED, true);
                drawing::write(paint, (221.0, 392.0), "LEFT", ENGRAVED, true);
                drawing::write(paint, (451.0, 392.0), "RIGHT", ENGRAVED, true);
            });
        });
    });
}

/// The lines in the wood of the sides, each a little different.
fn grain(paint: &mut Painter) {
    for line in 0..34 {
        let at = line as f32;
        let y = CASE.y + at * 10.4;
        let bend = 5.0 * (at * 1.7).sin();
        for x in [CASE.x, FACE.right()] {
            let wood = Path::new()
                .move_to((x - 2.0, y))
                .bend_to((x + 14.0, y + bend), (x + 28.0, y + 2.0 * (at * 0.9).cos()));
            let width = 1.0 + 0.8 * (at * 2.3).sin().abs();
            paint.stroke(&wood, width, GRAIN.alpha(0.55));
        }
    }
}

/// Aluminum that was brushed from left to right.
fn brushed(paint: &mut Painter) {
    for line in 0..FACE.height as usize / 2 {
        let light = ((line * 37 + line * line * 11) % 17) as f32 / 17.0;
        let color = if light > 0.5 {
            kroma::WHITE
        } else {
            METAL_DARK
        };
        let y = FACE.y + line as f32 * 2.0;
        paint.rect(
            Area::new(FACE.x, y, FACE.width, 1.0),
            color.alpha(0.05 + 0.13 * (light - 0.5).abs()),
        );
    }
}

fn screw(paint: &mut Painter, center: Point) {
    paint.circle(center, 5.0, METAL_DARK);
    paint.circle((center.x, center.y - 0.5), 4.2, rgb(0xb9b7b0));
    paint.turned(center.x + center.y, center, |paint| {
        paint.rect(
            Area::new(center.x - 3.5, center.y - 0.75, 7.0, 1.5),
            ENGRAVED,
        );
    });
}

/// Dark glass with the song on it, and the length of it as the band of a tuner.
fn scale(paint: &mut Painter, tuner: &State, song: usize, done: f32) {
    let area = tuner.area;
    paint.rounded(area, 3.0, METAL_DARK);
    paint.rounded(area.shrink(2.0), 2.0, GLASS);
    let song = &SONGS[song];
    let (left, width) = (area.x + 18.0, area.width - 36.0);
    paint.font(NARROW, |paint| {
        paint.lettered(17.0, 500.0, |paint| {
            drawing::write(paint, (left, area.y + 22.0), song.name, LAMP, false);
            let room = paint.text_size(song.by).width;
            let at = (left + width - room, area.y + 22.0);
            drawing::write(paint, at, song.by, LAMP.alpha(0.7), false);
        });
        paint.lettered(12.0, 500.0, |paint| {
            for tick in 0..=(song.seconds / 15.0) as usize {
                let x = left + width * tick as f32 * 15.0 / song.seconds;
                let is_minute = tick.is_multiple_of(4);
                let height = if is_minute { 11.0 } else { 6.0 };
                let line = Area::new(x - 0.5, area.y + 58.0 - height, 1.0, height);
                paint.rect(line, LAMP.alpha(0.85));
                if is_minute {
                    let words = format!("{}", tick / 4);
                    drawing::write(paint, (x, area.y + 70.0), &words, LAMP, true);
                }
            }
        });
    });
    let needle = left + width * done;
    paint.rect(
        Area::new(needle - 1.0, area.y + 40.0, 2.0, area.height - 48.0),
        NEEDLE,
    );
}

/// A meter with a lamp behind its paper. The needle swings with the music.
fn meter(paint: &mut Painter, area: Area, level: f32) {
    paint.rounded(area, 3.0, METAL_DARK);
    let paper = area.shrink(3.0);
    let light = Fill::outward([(0.0, rgb(0xffefbd)), (1.0, LIT.mix(rgb(0xb87a2c), 0.35))]);
    paint.rounded(paper, 2.0, light.centered(0.5, 1.0));
    let pivot = Point::new(area.center().x, area.bottom() + 34.0);
    let reach = 122.0;
    let angle_of = |level: f32| -132.0 + 84.0 * level.clamp(0.0, 1.0);
    let place = |level: f32, radius: f32| {
        let angle = angle_of(level).to_radians();
        Point::new(
            pivot.x + radius * angle.cos(),
            pivot.y + radius * angle.sin(),
        )
    };
    const LOUD: f32 = 0.72;
    let band = |from: f32, to: f32| Path::arc(pivot, reach, angle_of(from), angle_of(to));
    paint.stroke(&band(0.0, LOUD), 2.0, ENGRAVED);
    paint.stroke(&band(LOUD, 1.0), Stroke::new(5.0).flat(), NEEDLE);
    let marks = ["20", "10", "7", "5", "3", "0", "3"];
    paint.font(NARROW, |paint| {
        paint.lettered(12.0, 500.0, |paint| {
            for (index, words) in marks.into_iter().enumerate() {
                let at = index as f32 / (marks.len() - 1) as f32;
                let color = if at > LOUD { NEEDLE } else { ENGRAVED };
                paint.line(place(at, reach), place(at, reach + 7.0), 1.5, color);
                let words_at = place(at, reach + 16.0);
                drawing::write(paint, (words_at.x, words_at.y), words, color, true);
            }
            drawing::write(
                paint,
                (area.center().x, area.y + 72.0),
                "VU",
                ENGRAVED,
                true,
            );
        });
    });
    paint.clipped(paper, 2.0, |paint| {
        paint.line(pivot, place(level, reach + 4.0), 1.8, ENGRAVED);
        let cover = Area::new(area.center().x - 24.0, area.bottom() - 12.0, 48.0, 24.0);
        paint.rounded(cover, 12.0, ENGRAVED);
    });
}

/// Turned metal: the light stays where it is while the mark goes around.
fn knob(paint: &mut Painter, knob: &State, volume: f32) {
    let center = knob.area.center();
    let radius = 62.0;
    paint.font(NARROW, |paint| {
        paint.lettered(12.0, 500.0, |paint| {
            for step in 0..=10 {
                let angle = (-90.0 - TURN + 2.0 * TURN * step as f32 / 10.0).to_radians();
                let at = |far: f32| (center.x + far * angle.cos(), center.y + far * angle.sin());
                paint.line(at(radius + 5.0), at(radius + 10.0), 1.5, ENGRAVED);
                drawing::write(paint, at(radius + 18.0), &step.to_string(), ENGRAVED, true);
            }
        });
    });
    let edge = Area::new(
        center.x - radius,
        center.y - radius,
        radius * 2.0,
        radius * 2.0,
    );
    let shade = Shadow {
        color: rgb(0x14120a).alpha(0.45),
        drop: 7.0,
        blur: 12.0,
    };
    paint.shadow(edge, radius, shade);
    paint.circle(center, radius, METAL_DARK);
    let (dark, light) = (rgb(0xa19f98), rgb(0xf4f3ee));
    let shine = [
        (0.0, dark),
        (0.14, light),
        (0.3, dark),
        (0.5, dark),
        (0.64, light),
        (0.8, dark),
        (1.0, dark),
    ];
    paint.circle(center, radius - 2.0, Fill::around(20.0, shine));
    let cap = METAL.mix(kroma::WHITE, 0.5 * knob.hover_amount);
    paint.circle(center, radius - 15.0, METAL_DARK);
    paint.circle(center, radius - 16.0, cap);
    paint.turned(-TURN + 2.0 * TURN * volume, center, |paint| {
        let mark = Area::new(center.x - 1.5, center.y - radius + 3.0, 3.0, 26.0);
        paint.rounded(mark, 1.5, NEEDLE);
    });
}

/// A square metal key, with a lamp that is on while the music plays.
fn key(sign: Sign, is_lit: bool) -> impl kroma::Look {
    move |paint: &mut Painter, key: &State| {
        let area = key.area;
        paint.rounded(area, 3.0, ENGRAVED);
        let top = area.shrink(2.0 + 1.5 * key.press_amount);
        let (light, dark) = (rgb(0xf4f3ee), rgb(0xb5b3ac));
        let face = Fill::gradient(light, dark, 90.0);
        paint.rounded(top, 2.0, face);
        paint.rounded(top.shrink(1.0), 1.0, METAL.mix(light, key.hover_amount));
        let center = Point::new(area.center().x, area.center().y + 3.0);
        sign.draw(paint, center, 12.0, ENGRAVED);
        let lamp = Area::new(area.center().x - 7.0, area.y + 8.0, 14.0, 3.0);
        paint.rounded(lamp, 1.5, if is_lit { NEEDLE } else { METAL_DARK });
    }
}
