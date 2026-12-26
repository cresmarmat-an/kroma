//! Colors and letters: typed ink on paper, on a desk with enamel instruments.

use kroma::{Area, Color, Painter, Point, State, Style, Theme, WHITE, rgb};

pub const DESK: Color = rgb(0xb9b39c);
pub const PAPER: Color = rgb(0xfdfcf4);
pub const BAR: Color = rgb(0xdcebd7);
pub const RULE: Color = rgb(0xa9c9a6);
pub const TYPED: Color = rgb(0x2b2c33);
/// The lower half of the ribbon, for degrees below zero.
pub const RED: Color = rgb(0xb3261e);
pub const MARKER: Color = rgb(0xffe45c);
pub const LABEL: Color = rgb(0x3a382e);
const KEY: Color = rgb(0xe9e3d0);
const KEY_SIDE: Color = rgb(0x8f8970);

pub const FILES: [&[u8]; 2] = [
    include_bytes!("fonts/Typed.ttf"),
    include_bytes!("fonts/TypedBold.ttf"),
];
pub const BOLD: f32 = 700.0;
pub const PLAIN: f32 = 400.0;

pub fn theme() -> Theme {
    let mut theme = Theme::light()
        .accent(rgb(0x2f6b45))
        .font("Courier Prime")
        .font_size(15.0)
        .radius(2.0)
        .control("window", Style::new().padding(0.0, 0.0))
        .control(
            "text_field",
            Style::new().fill(PAPER).border(1.0, KEY_SIDE).radius(2.0),
        );
    theme.background = DESK;
    theme.text = LABEL;
    theme
}

/// The half of the ribbon that a temperature is typed with.
pub fn ribbon(warmth: f32) -> Color {
    if warmth < 0.0 { RED } else { TYPED }
}

/// Writes one line from `x` on. `y` is the middle of its height.
pub fn typed(paint: &mut Painter, (x, y): (f32, f32), words: &str, color: Color) {
    let room = paint.text_size(words);
    let line = Area::new(x, y - room.height / 2.0, room.width, room.height);
    paint.text(line, words, color);
}

/// A key of an old terminal. It sits on its side and goes down into the desk.
pub fn key(paint: &mut Painter, key: &State) {
    const HEIGHT: f32 = 4.0;
    let body = Area {
        height: key.area.height - HEIGHT,
        ..key.area
    };
    let top = body.down(HEIGHT * 0.75 * key.press_amount);
    paint.rounded(body.down(HEIGHT), 4.0, KEY_SIDE);
    paint.rounded(top, 4.0, KEY.mix(WHITE, 0.7 * key.hover_amount));
    paint.outline(top, 4.0, 1.0, KEY_SIDE);
    let label = if key.disabled { KEY_SIDE } else { LABEL };
    paint.text(top, key.label, label);
}

/// A line of holes or teeth along the edge of the paper.
pub fn hole(paint: &mut Painter, center: Point) {
    paint.circle(center, 5.0, DESK.mix(LABEL, 0.25));
    paint.circle(Point::new(center.x, center.y + 0.8), 4.2, DESK);
}
