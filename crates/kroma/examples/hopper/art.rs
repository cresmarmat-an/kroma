//! Colors and drawings: white cards and a strip of film on a green cutting mat.

use kroma::{Area, Color, Painter, Path, Point, State, Style, Theme, WHITE, rgb};

use crate::sprite::{COLORS, Frame, HEIGHT, WIDTH};

const MAT: Color = rgb(0x2c6a54);
const MAT_LINE: Color = rgb(0x6fa892);
pub const CARD: Color = rgb(0xf4f4ef);
pub const PAPER: Color = rgb(0xffffff);
const PAPER_LINE: Color = rgb(0xdfe3e0);
/// The side of a card, seen from above.
pub const SHADE: Color = rgb(0x163c2f);
const FILM: Color = rgb(0x1b1c1e);
const INK: Color = rgb(0x22282a);
pub const ORANGE: Color = rgb(0xf0561d);

pub const FILES: [&[u8]; 2] = [
    include_bytes!("../playhouse/fonts/Text.ttf"),
    include_bytes!("../playhouse/fonts/Bold.ttf"),
];

pub fn theme() -> Theme {
    let mut theme = Theme::light()
        .accent(rgb(0xc8400f))
        .font("Sofia Sans Condensed")
        .font_size(15.0)
        .radius(3.0)
        .control("window", Style::new().padding(0.0, 0.0));
    theme.background = MAT;
    theme.surface = CARD;
    theme.text = INK;
    theme
}

/// The mat: a line every centimeter, a stronger one every five, and numbers along two edges.
pub fn mat(paint: &mut Painter, area: Area) {
    const STEP: f32 = 26.0;
    paint.rect(area, MAT);
    let lines =
        |length: f32| (0..(length / STEP) as usize + 1).map(|line| (line, line as f32 * STEP));
    for (line, x) in lines(area.width) {
        let color = MAT_LINE.alpha(if line % 5 == 0 { 0.42 } else { 0.16 });
        paint.rect(Area::new(area.x + x, area.y, 1.0, area.height), color);
    }
    for (line, y) in lines(area.height) {
        let color = MAT_LINE.alpha(if line % 5 == 0 { 0.42 } else { 0.16 });
        paint.rect(Area::new(area.x, area.y + y, area.width, 1.0), color);
    }
    paint.lettered(11.0, 500.0, |paint| {
        for (line, x) in lines(area.width).skip(1).filter(|(line, _)| line % 5 == 0) {
            let place = Area::new(area.x + x + 3.0, area.y + 1.0, 20.0, 14.0);
            paint.text_at(place, &line.to_string(), MAT_LINE, kroma::TextPlace::Start);
        }
    });
}

/// The paper that the picture is on, with a line around every cell.
pub fn paper(paint: &mut Painter, area: Area, has_lines: bool) {
    paint.rect(area.grow(6.0).down(2.0), SHADE);
    paint.rect(area.grow(6.0), CARD);
    paint.rect(area, PAPER);
    if !has_lines {
        return;
    }
    let cell = area.width / WIDTH as f32;
    for x in 1..WIDTH {
        let line = Area::new(area.x + x as f32 * cell, area.y, 1.0, area.height);
        paint.rect(line, PAPER_LINE);
    }
    for y in 1..HEIGHT {
        let line = Area::new(area.x, area.y + y as f32 * cell, area.width, 1.0);
        paint.rect(line, PAPER_LINE);
    }
}

pub fn frame(paint: &mut Painter, area: Area, frame: &Frame, colors: &[Color; COLORS]) {
    let cell = area.width / WIDTH as f32;
    // Edges on whole pixels of the screen, or the paper would shine through between two cells.
    let pixel = paint.pixel();
    let edge = |start: f32, cells: usize| ((start + cells as f32 * cell) / pixel).round() * pixel;
    for run in frame.runs() {
        let (x, y) = run.start;
        let (left, top) = (edge(area.x, x), edge(area.y, y));
        let (right, bottom) = (edge(area.x, x + run.length), edge(area.y, y + 1));
        let place = Area::new(left, top, right - left, bottom - top);
        paint.rect(place, colors[usize::from(run.color)]);
    }
}

/// The holes along both edges of the film.
pub fn film(paint: &mut Painter, area: Area) {
    const STEP: f32 = 22.0;
    paint.rect(area, FILM);
    for hole in 0..(area.width / STEP) as usize + 1 {
        let x = area.x + 6.0 + hole as f32 * STEP;
        for y in [area.y + 6.0, area.bottom() - 14.0] {
            paint.rounded(Area::new(x, y, 11.0, 8.0), 2.0, MAT);
        }
    }
}

/// A flat button on a card.
fn face(paint: &mut Painter, button: &State, is_on: bool) -> Color {
    let quiet = INK.alpha(0.1 * button.hover_amount + 0.08 * button.press_amount);
    paint.rounded(button.area, 3.0, if is_on { INK } else { quiet });
    match (is_on, button.disabled) {
        (true, _) => WHITE,
        (false, true) => INK.alpha(0.35),
        (false, false) => INK,
    }
}

/// What the hand holds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tool {
    Pencil,
    Eraser,
    Bucket,
    Dropper,
}

impl Tool {
    /// Every tool, with its name and its key.
    pub const ALL: [(Self, &str, &str); 4] = [
        (Self::Pencil, "Pencil", "B"),
        (Self::Eraser, "Eraser", "E"),
        (Self::Bucket, "Bucket", "G"),
        (Self::Dropper, "Dropper", "I"),
    ];

    pub fn draw(self, paint: &mut Painter, button: &State, is_on: bool) {
        let color = face(paint, button, is_on);
        let Point { x, y } = button.area.center();
        let shape = |points: &[(f32, f32)]| {
            let points: Vec<Point> = points
                .iter()
                .map(|&(across, down)| Point::new(x + across, y + down))
                .collect();
            Path::polygon(&points)
        };
        match self {
            Self::Pencil => paint.turned(45.0, (x, y), |paint| {
                paint.fill(
                    &shape(&[(-3.5, -12.0), (3.5, -12.0), (3.5, -9.5), (-3.5, -9.5)]),
                    ORANGE,
                );
                paint.fill(
                    &shape(&[(-3.5, -8.0), (3.5, -8.0), (3.5, 6.0), (-3.5, 6.0)]),
                    color,
                );
                paint.fill(&shape(&[(-3.5, 7.0), (3.5, 7.0), (0.0, 13.0)]), color);
            }),
            Self::Eraser => paint.turned(45.0, (x, y), |paint| {
                paint.fill(
                    &shape(&[(-5.0, -11.0), (5.0, -11.0), (5.0, 3.0), (-5.0, 3.0)]),
                    color,
                );
                paint.fill(
                    &shape(&[(-5.0, 4.5), (5.0, 4.5), (5.0, 10.0), (-5.0, 10.0)]),
                    ORANGE,
                );
            }),
            Self::Bucket => {
                paint.turned(-24.0, (x, y), |paint| {
                    let pot = [(-8.0, -5.0), (8.0, -5.0), (6.0, 9.0), (-6.0, 9.0)];
                    paint.fill(&shape(&pot), color);
                    let handle = Path::arc((x, y - 5.0), 6.5, 180.0, 360.0);
                    paint.stroke(&handle, 2.0, color);
                });
                let drop = Path::new()
                    .move_to((x - 11.5, y - 2.0))
                    .bend_to((x - 7.5, y + 6.0), (x - 11.5, y + 7.0))
                    .bend_to((x - 15.5, y + 6.0), (x - 11.5, y - 2.0));
                paint.fill(&drop, ORANGE);
            }
            Self::Dropper => paint.turned(45.0, (x, y), |paint| {
                paint.rounded(Area::new(x - 4.0, y - 13.0, 8.0, 8.0), 3.5, ORANGE);
                paint.rect(Area::new(x - 6.0, y - 5.5, 12.0, 3.0), color);
                let glass = [
                    (-3.0, -1.0),
                    (3.0, -1.0),
                    (3.0, 7.0),
                    (0.0, 13.0),
                    (-3.0, 7.0),
                ];
                paint.fill(&shape(&glass), color);
            }),
        }
    }
}

/// The button that starts and stops the animation.
pub fn play(paint: &mut Painter, button: &State, is_playing: bool) {
    let color = face(paint, button, false);
    paint.outline(button.area, 3.0, 1.0, INK.alpha(0.3));
    let Point { x, y } = button.area.center();
    if is_playing {
        for left in [x - 6.0, x + 2.0] {
            paint.rect(Area::new(left, y - 7.0, 4.0, 14.0), color);
        }
    } else {
        let arrow = [(x - 5.0, y - 8.0), (x + 8.0, y), (x - 5.0, y + 8.0)];
        paint.fill(&Path::polygon(&arrow.map(Point::from)), color);
    }
}

/// A color of the box. The first one stands for no color, and shows the paper with a line on it.
pub fn swatch(paint: &mut Painter, button: &State, color: Option<Color>, is_picked: bool) {
    let area = button.area.shrink(1.5);
    paint.rect(area, color.unwrap_or(PAPER));
    if color.is_none() {
        paint.line(
            (area.x, area.bottom()),
            (area.right(), area.y),
            1.5,
            rgb(0xd0342c),
        );
    }
    paint.outline(area, 0.0, 1.0, INK.alpha(0.35));
    if is_picked {
        paint.outline(button.area.grow(1.5), 2.0, 2.5, INK);
        paint.outline(button.area.shrink(1.0), 0.0, 1.5, WHITE);
    } else if button.hover_amount > 0.0 {
        paint.outline(
            button.area.grow(0.5),
            1.0,
            1.5,
            INK.alpha(button.hover_amount),
        );
    }
}

/// One picture of the film, with its number.
pub fn exposure(
    paint: &mut Painter,
    button: &State,
    picture: &Frame,
    colors: &[Color; COLORS],
    number: usize,
    is_picked: bool,
) {
    let area = button.area;
    let image = Area {
        height: area.width * HEIGHT as f32 / WIDTH as f32,
        ..area
    };
    let paper = rgb(0xd9ddd6).mix(PAPER, button.hover_amount.max(f32::from(is_picked)));
    paint.rect(image, paper);
    frame(paint, image, picture, colors);
    if is_picked {
        paint.outline(image.grow(3.0), 1.0, 3.0, ORANGE);
    }
    let words = Area::new(
        area.x,
        image.bottom() + 2.0,
        area.width,
        area.bottom() - image.bottom(),
    );
    let color = if is_picked { ORANGE } else { rgb(0xa9adab) };
    paint.lettered(13.0, 700.0, |paint| {
        paint.text(words, &number.to_string(), color)
    });
}

/// The place after the last picture, where another one fits.
pub fn blank(paint: &mut Painter, button: &State) {
    let image = Area {
        height: button.area.width * HEIGHT as f32 / WIDTH as f32,
        ..button.area
    };
    let color = rgb(0x7e8380).mix(WHITE, button.hover_amount);
    paint.outline(image, 1.0, 1.5, color);
    let Point { x, y } = image.center();
    paint.rect(Area::new(x - 9.0, y - 1.5, 18.0, 3.0), color);
    paint.rect(Area::new(x - 1.5, y - 9.0, 3.0, 18.0), color);
}
