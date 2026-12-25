//! Colors and letters of the app: a poster printed in a few flat inks.

use kroma::{Area, Color, Painter, Style, Theme, rgb};

pub const PAPER: Color = rgb(0xf4b6c4);
/// Chairs that somebody else has.
pub const FADED: Color = rgb(0xe79fb0);
pub const RED: Color = rgb(0xe0301e);
pub const ORANGE: Color = rgb(0xf58220);
pub const MAROON: Color = rgb(0x6b1026);
pub const NIGHT: Color = rgb(0x13244a);
pub const CARD: Color = rgb(0xfffaf5);

/// Tall letters for the title, and narrow ones for everything else.
pub const POSTER: &str = "Sofia Sans Extra Condensed";
pub const PLAIN: &str = "Sofia Sans Condensed";
pub const FILES: [&[u8]; 3] = [
    include_bytes!("fonts/Poster.ttf"),
    include_bytes!("fonts/Text.ttf"),
    include_bytes!("fonts/Bold.ttf"),
];

pub const BLACK: f32 = 900.0;
pub const BOLD: f32 = 700.0;
pub const MEDIUM: f32 = 500.0;

pub fn theme() -> Theme {
    let mut theme = Theme::light()
        .accent(NIGHT)
        .font(PLAIN)
        .font_size(15.0)
        .control("window", Style::new().padding(0.0, 0.0));
    theme.background = PAPER;
    theme
}

/// Where a line of words stands: its left end, its middle or its right end.
#[derive(Clone, Copy)]
pub enum Side {
    Left,
    Middle,
    Right,
}

/// Writes one line. `y` is the middle of its height.
pub fn write(
    paint: &mut Painter,
    (x, y): (f32, f32),
    words: &str,
    (size, weight): (f32, f32),
    color: Color,
    side: Side,
) {
    paint.lettered(size, weight, |paint| {
        let room = paint.text_size(words);
        let left = match side {
            Side::Left => x,
            Side::Middle => x - room.width / 2.0,
            Side::Right => x - room.width,
        };
        let line = Area::new(left, y - room.height / 2.0, room.width, room.height);
        paint.text(line, words, color);
    });
}
