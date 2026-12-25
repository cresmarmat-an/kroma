//! Colors and letters of the app.

use kroma::{Area, Color, Painter, Style, Theme, rgb};

/// The window behind the panels, and the panels themselves.
pub const GROUND: Color = rgb(0x26292b);
pub const PANEL: Color = rgb(0x121415);
/// The yellow of diving gear, which has to be seen in bad water.
pub const YELLOW: Color = rgb(0xffc928);
pub const CARD: Color = rgb(0xffffff);
pub const WHITE: Color = kroma::WHITE;
pub const INK: Color = rgb(0x0e1011);
pub const CLOUD: Color = rgb(0xeef1f0);
pub const QUIET: Color = rgb(0x8d9496);

pub const FONT: &str = "Albert Sans";
pub const FILE: &[u8] = include_bytes!("fonts/AlbertSans.ttf");

pub const LIGHT: f32 = 300.0;
pub const NORMAL: f32 = 400.0;
pub const MEDIUM: f32 = 500.0;
pub const SEMIBOLD: f32 = 600.0;

pub fn theme() -> Theme {
    let mut theme = Theme::dark()
        .accent(YELLOW)
        .font(FONT)
        .font_size(13.0)
        .spacing(6.0)
        .control("window", Style::new().padding(0.0, 0.0));
    theme.background = GROUND;
    theme
}

/// Where a line of words stands: its left end, its middle or its right end.
#[derive(Clone, Copy)]
pub enum Side {
    Left,
    Middle,
    Right,
}

/// Writes one line. `y` is the middle of its height. Returns how wide the line is.
pub fn write(
    paint: &mut Painter,
    (x, y): (f32, f32),
    words: &str,
    (size, weight): (f32, f32),
    color: Color,
    side: Side,
) -> f32 {
    let mut width = 0.0;
    paint.lettered(size, weight, |paint| {
        let room = paint.text_size(words);
        let left = match side {
            Side::Left => x,
            Side::Middle => x - room.width / 2.0,
            Side::Right => x - room.width,
        };
        paint.text(
            Area::new(left, y - room.height / 2.0, room.width, room.height),
            words,
            color,
        );
        width = room.width;
    });
    width
}
