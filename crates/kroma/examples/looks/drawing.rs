//! What the three drawings share: sizes, fonts and the signs on the buttons.

use kroma::{Area, Color, Painter, Path, Point, Size};

pub const WIDTH: f32 = 880.0;
pub const HEIGHT: f32 = 560.0;

pub const NARROW: &str = "Oswald";
pub const PIXEL: &str = "Silkscreen";
pub const FILES: [&[u8]; 2] = [
    include_bytes!("fonts/Radio.ttf"),
    include_bytes!("fonts/Pixel.ttf"),
];

/// Keeps the player in the middle of a larger window.
pub fn corner(window: Size) -> (f32, f32) {
    let beside = |room: f32, needed: f32| ((room - needed) / 2.0).max(0.0).round();
    (beside(window.width, WIDTH), beside(window.height, HEIGHT))
}

/// Writes one line from `x` on, or around it. `y` is the middle of its height.
pub fn write(paint: &mut Painter, (x, y): (f32, f32), words: &str, color: Color, in_middle: bool) {
    let room = paint.text_size(words);
    let left = if in_middle { x - room.width / 2.0 } else { x };
    paint.text(
        Area::new(left, y - room.height / 2.0, room.width, room.height),
        words,
        color,
    );
}

/// The sign that says what a button does.
#[derive(Clone, Copy)]
pub enum Sign {
    Play,
    Pause,
    Back,
    Next,
}

impl Sign {
    pub const fn play(is_playing: bool) -> Self {
        if is_playing { Self::Pause } else { Self::Play }
    }

    /// Draws it around a point, `size` high.
    pub fn draw(self, paint: &mut Painter, center: Point, size: f32, color: Color) {
        let half = size / 2.0;
        let arrow = |tip: f32, back: f32| {
            Path::polygon(&[
                Point::new(center.x + tip, center.y),
                Point::new(center.x + back, center.y - half),
                Point::new(center.x + back, center.y + half),
            ])
        };
        let mut bar = |left: f32| {
            let bar = Area::new(center.x + left, center.y - half, size * 0.24, size);
            paint.rect(bar, color);
        };
        match self {
            Self::Play => paint.fill(&arrow(half, -half * 0.8), color),
            Self::Pause => {
                bar(-size * 0.36);
                bar(size * 0.12);
            }
            Self::Back => {
                bar(-half);
                paint.fill(&arrow(-size * 0.26, half), color);
            }
            Self::Next => {
                bar(half - size * 0.24);
                paint.fill(&arrow(size * 0.26, -half), color);
            }
        }
    }
}
