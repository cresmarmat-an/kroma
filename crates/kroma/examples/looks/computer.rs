//! 1998: a program on a computer, in gray with raised edges and one font made of pixels.

use kroma::{Area, Color, Painter, Point, State, Ui, WHITE, rgb};

use crate::drawing::{self, PIXEL, Sign};
use crate::player::{self, Player, SONGS};

const DESKTOP: Color = rgb(0x4d7f7a);
const GRAY: Color = rgb(0xc6c3bb);
const LIGHT: Color = rgb(0xf5f3ee);
const DARK: Color = rgb(0x7d7a72);
const BLACK: Color = rgb(0x1c1c1a);
const TITLE: Color = rgb(0x26407c);
const SCREEN: Color = rgb(0x1d2a1c);
const GREEN: Color = rgb(0x8fe36b);
const AMBER: Color = rgb(0xf2c14b);

const WINDOW: Area = Area::new(140.0, 40.0, 600.0, 436.0);
const DISPLAY: Area = Area::new(156.0, 82.0, 568.0, 122.0);
const LIST: Area = Area::new(156.0, 290.0, 568.0, 170.0);
const ROW: f32 = 23.0;
const BARS: usize = 19;

pub fn show(ui: &mut Ui, player: &mut Player) {
    player::backdrop(ui, window);
    ui.at(DISPLAY.x, DISPLAY.y, |ui| {
        let (song, clock) = (player.song, player.clock());
        let bars: [f32; BARS] = std::array::from_fn(|part| player.loudness(part));
        player::title(
            ui,
            player,
            (DISPLAY.width, DISPLAY.height),
            move |paint: &mut Painter, state: &State| {
                display(paint, state.area, song, clock, &bars)
            },
        );
    });
    ui.at(DISPLAY.x, 216.0, |ui| {
        let done = player.done;
        player.song_strip(
            ui,
            (DISPLAY.width, 22.0),
            move |paint: &mut Painter, strip: &State| {
                slot(paint, strip, done);
            },
        );
    });
    player::side_by_side(ui, (DISPLAY.x, 246.0), 4.0, |ui| {
        const KEY: (f32, f32) = (58.0, 32.0);
        player.back_button(ui, KEY, key(Sign::Back));
        let sign = Sign::play(player.is_playing);
        player.play_button(ui, KEY, key(sign));
        player.next_button(ui, KEY, key(Sign::Next));
    });
    ui.at(DISPLAY.right() - 190.0, 246.0, |ui| {
        let volume = player.volume;
        player.volume_knob(
            ui,
            (190.0, 32.0),
            move |paint: &mut Painter, state: &State| {
                wedge(paint, state, volume);
            },
        );
    });
    songs(ui, player);
}

fn songs(ui: &mut Ui, player: &mut Player) {
    ui.at(LIST.x + 2.0, LIST.y + 4.0, |ui| {
        for (index, song) in SONGS.iter().enumerate() {
            let is_on = index == player.song;
            let line = ui
                .button(song.name)
                .look(move |paint: &mut Painter, line: &State| row(paint, line, index, is_on))
                .width(LIST.width - 4.0)
                .height(ROW);
            if line.clicked() {
                player.choose(index);
            }
        }
    })
    .gap(0.0);
}

/// Two light edges and two dark ones make something stand out, or lie deeper when they change
/// places.
fn raised(paint: &mut Painter, area: Area, face: Color, is_up: bool) {
    let (first, last) = if is_up { (LIGHT, DARK) } else { (DARK, LIGHT) };
    paint.rect(area, face);
    paint.rect(
        Area {
            height: 2.0,
            ..area
        },
        first,
    );
    paint.rect(Area { width: 2.0, ..area }, first);
    paint.rect(
        Area::new(area.x, area.bottom() - 2.0, area.width, 2.0),
        last,
    );
    paint.rect(
        Area::new(area.right() - 2.0, area.y, 2.0, area.height),
        last,
    );
}

fn window(paint: &mut Painter, area: Area) {
    paint.rect(area, DESKTOP);
    paint.moved(area.x, area.y, |paint| {
        paint.rect(WINDOW.grow(1.0), BLACK);
        raised(paint, WINDOW, GRAY, true);
        let bar = Area::new(WINDOW.x + 5.0, WINDOW.y + 5.0, WINDOW.width - 10.0, 26.0);
        paint.rect(bar, TITLE);
        pixels(paint, 16.0, |paint| {
            drawing::write(
                paint,
                (bar.x + 10.0, bar.center().y),
                "Player",
                WHITE,
                false,
            );
        });
        raised(paint, LIST.grow(2.0), rgb(0xfffef8), false);
    });
}

fn pixels(paint: &mut Painter, size: f32, draw: impl FnOnce(&mut Painter)) {
    paint.font(PIXEL, |paint| paint.lettered(size, 400.0, draw));
}

fn display(
    paint: &mut Painter,
    area: Area,
    song: usize,
    (minutes, seconds): (u32, u32),
    bars: &[f32],
) {
    raised(paint, area, SCREEN, false);
    pixels(paint, 48.0, |paint| {
        let words = format!("{minutes}:{seconds:02}");
        drawing::write(paint, (area.x + 18.0, area.y + 42.0), &words, GREEN, false);
    });
    pixels(paint, 16.0, |paint| {
        let song = &SONGS[song];
        let words = format!("{} - {}", song.name, song.by);
        drawing::write(paint, (area.x + 20.0, area.y + 94.0), &words, GREEN, false);
    });
    const CELLS: usize = 12;
    let left = area.right() - 18.0 - bars.len() as f32 * 12.0;
    for (bar, loudness) in bars.iter().enumerate() {
        let lit = (loudness * CELLS as f32).round() as usize;
        for cell in 0..CELLS {
            let at = Area::new(
                left + bar as f32 * 12.0,
                area.y + 66.0 - cell as f32 * 5.0,
                10.0,
                3.0,
            );
            let color = if cell > 8 { AMBER } else { GREEN };
            let shown = if cell < lit { 1.0 } else { 0.12 };
            paint.rect(at, color.alpha(shown));
        }
    }
}

fn slot(paint: &mut Painter, strip: &State, done: f32) {
    const HANDLE: f32 = 26.0;
    let area = strip.area;
    let groove = Area::new(area.x, area.center().y - 4.0, area.width, 8.0);
    raised(paint, groove, DARK.mix(BLACK, 0.3), false);
    let handle = Area {
        x: area.x + (area.width - HANDLE) * done,
        width: HANDLE,
        ..area
    };
    raised(paint, handle, face(strip), true);
    for line in [-4.0, 0.0, 4.0] {
        let line = Area::new(handle.center().x + line - 1.0, handle.y + 6.0, 1.0, 10.0);
        paint.rect(line, DARK);
    }
}

fn face(control: &State) -> Color {
    GRAY.mix(LIGHT, 0.45 * control.hover_amount)
}

fn key(sign: Sign) -> impl kroma::Look {
    move |paint: &mut Painter, key: &State| {
        raised(paint, key.area, face(key), !key.pressed);
        let down = if key.pressed { 1.0 } else { 0.0 };
        let center = key.area.center();
        let center = Point::new(center.x + down, center.y + down);
        sign.draw(paint, center, 12.0, BLACK);
    }
}

/// Steps that get taller. Dragging across them makes it louder.
fn wedge(paint: &mut Painter, state: &State, volume: f32) {
    const STEPS: usize = 14;
    let area = state.area;
    let lit = (volume * STEPS as f32).round() as usize;
    let wide = area.width / STEPS as f32;
    for step in 0..STEPS {
        let height = 6.0 + 26.0 * step as f32 / (STEPS - 1) as f32;
        let place = Area::new(
            area.x + wide * step as f32,
            area.bottom() - height,
            wide - 3.0,
            height,
        );
        let on = TITLE.mix(rgb(0x5b7fd0), 0.6 * state.hover_amount);
        paint.rect(place, if step < lit { on } else { DARK.alpha(0.45) });
    }
}

fn row(paint: &mut Painter, line: &State, index: usize, is_on: bool) {
    let area = line.area;
    let song = &SONGS[index];
    if is_on {
        paint.rect(area, TITLE);
    } else {
        paint.rect(area, TITLE.alpha(0.14 * line.hover_amount));
    }
    let color = if is_on { WHITE } else { BLACK };
    pixels(paint, 16.0, |paint| {
        let middle = area.center().y;
        let words = format!("{}. {}", index + 1, song.name);
        drawing::write(paint, (area.x + 10.0, middle), &words, color, false);
        let seconds = song.seconds as u32;
        let words = format!("{}:{:02}", seconds / 60, seconds % 60);
        let left = area.right() - 12.0 - paint.text_size(&words).width;
        drawing::write(paint, (left, middle), &words, color, false);
    });
}
