//! Kroma's name as it stands in the README: letters cut from sheets of colored light, which mix
//! where they overlap. Give it a folder, and it saves the pictures there instead of opening.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::Path as FilePath;

use kroma::testing::Tester;
use kroma::{Area, CLEAR, Color, Fill, Painter, Path, Point, Role, State, Style, Theme, Ui, rgb};

/// Height of the letters, and the width of the strokes they are made of.
const TALL: f32 = 120.0;
const THICK: f32 = 31.0;
const BETWEEN: f32 = 15.0;
const MARGIN: f32 = 12.0;
const WIDTHS: [f32; 5] = [106.0, 100.0, TALL, 136.0, 130.0];
/// Sharp enough for screens with twice as many pixels.
const SAVED_SCALE: f32 = 3.0;

/// The sheets of light, from warm to cold.
#[derive(Clone, Copy)]
struct Lights {
    red: Color,
    orange: Color,
    yellow: Color,
    green: Color,
    blue: Color,
    violet: Color,
    pink: Color,
    /// How much each sheet covers the one behind it.
    cover: f32,
}

const ON_DARK: Lights = Lights {
    red: rgb(0xff4d4d),
    orange: rgb(0xff8a1f),
    yellow: rgb(0xffc933),
    green: rgb(0x1fd6a2),
    blue: rgb(0x2f8bff),
    violet: rgb(0x8f5bff),
    pink: rgb(0xff4fa3),
    cover: 0.86,
};
/// Deeper colors, because yellow and green get lost on white.
const ON_LIGHT: Lights = Lights {
    red: rgb(0xe5333b),
    orange: rgb(0xf26a00),
    yellow: rgb(0xf2a100),
    green: rgb(0x00a87e),
    blue: rgb(0x1769e0),
    violet: rgb(0x6d3be0),
    pink: rgb(0xe0307f),
    cover: 0.86,
};

fn main() -> kroma::Result {
    let whole = title_size();
    if let Some(folder) = std::env::args().nth(1) {
        for (name, lights) in [("title-dark.png", ON_DARK), ("title-light.png", ON_LIGHT)] {
            let picture = Tester::new(move |ui| title(ui, lights))
                .theme(bare(CLEAR))
                .window(whole.0, whole.1, SAVED_SCALE)
                .screenshot()?;
            picture.save(FilePath::new(&folder).join(name))?;
        }
        return Ok(());
    }
    kroma::app("Kroma")
        .theme(bare(rgb(0x0d1117)))
        .size(whole.0, whole.1)
        .run(|ui| title(ui, ON_DARK))
}

fn title_size() -> (f32, f32) {
    let gaps = BETWEEN * (WIDTHS.len() - 1) as f32;
    let letters: f32 = WIDTHS.iter().sum();
    (letters + gaps + MARGIN * 2.0, TALL + MARGIN * 2.0)
}

/// Nothing but a background, up to the edge of the window.
fn bare(background: Color) -> Theme {
    let mut theme = Theme::dark().control("window", Style::new().padding(MARGIN, MARGIN));
    theme.background = background;
    theme
}

fn title(ui: &mut Ui, lights: Lights) {
    let whole = title_size();
    ui.custom(Role::Heading, "Kroma")
        .size(whole.0 - MARGIN * 2.0, TALL)
        .draw(move |paint: &mut Painter, title: &State| {
            let mut left = title.area.x;
            for (letter, width) in [k, r, o, m, a].into_iter().zip(WIDTHS) {
                let mut pen = Pen {
                    paint,
                    left,
                    top: title.area.y,
                    cover: lights.cover,
                };
                letter(&mut pen, &lights);
                left += width + BETWEEN;
            }
        });
}

/// Draws the strokes of one letter, measured from its top left corner.
struct Pen<'a, 'b> {
    paint: &'a mut Painter<'b>,
    left: f32,
    top: f32,
    cover: f32,
}

impl Pen<'_, '_> {
    fn sheet(&mut self, form: Path, color: Color) {
        self.paint
            .fill(&form.moved(self.left, self.top), color.alpha(self.cover));
    }

    fn upright(&mut self, x: f32, color: Color) {
        let points = [(x, 0.0), (x + THICK, 0.0), (x + THICK, TALL), (x, TALL)];
        self.sheet(form(&points), color);
    }

    /// A slanted stroke, cut level at both ends.
    fn slant(&mut self, from: (f32, f32), to: (f32, f32), wide: f32, color: Color) {
        let points = [from, (from.0 + wide, from.1), (to.0 + wide, to.1), to];
        self.sheet(form(&points), color);
    }
}

fn form(points: &[(f32, f32)]) -> Path {
    let points: Vec<Point> = points.iter().copied().map(Point::from).collect();
    Path::polygon(&points)
}

fn k(pen: &mut Pen, lights: &Lights) {
    pen.slant((66.0, 0.0), (0.0, 76.0), 40.0, lights.orange);
    pen.slant((26.0, 44.0), (66.0, TALL), 40.0, lights.pink);
    pen.upright(0.0, lights.red);
}

fn r(pen: &mut Pen, lights: &Lights) {
    let outside = Path::rounded(Area::new(0.0, 0.0, 94.0, 78.0), [0.0, 39.0, 39.0, 0.0]);
    let inside = Path::rounded(Area::new(THICK, 27.0, 34.0, 24.0), [0.0, 12.0, 12.0, 0.0]);
    pen.slant((28.0, 58.0), (59.0, TALL), 41.0, lights.red);
    pen.sheet(outside.hole(&inside), lights.yellow);
    pen.upright(0.0, lights.orange);
}

/// The one letter with every color in it.
fn o(pen: &mut Pen, lights: &Lights) {
    let Lights {
        red,
        orange,
        yellow,
        green,
        blue,
        violet,
        pink,
        ..
    } = *lights;
    let around = [yellow, green, blue, violet, pink, red, orange, yellow];
    let last = (around.len() - 1) as f32;
    let colors = around.into_iter().enumerate();
    let light = Fill::around(
        180.0,
        colors.map(|(place, color)| (place as f32 / last, color)),
    );
    let center = Point::new(pen.left + TALL / 2.0, pen.top + TALL / 2.0);
    let hole = Path::circle(center, TALL / 2.0 - THICK);
    let ring = Path::circle(center, TALL / 2.0).hole(&hole);
    pen.paint.fill(&ring, light);
}

fn m(pen: &mut Pen, lights: &Lights) {
    pen.slant((0.0, 0.0), (48.0, 92.0), 40.0, lights.blue);
    pen.slant((96.0, 0.0), (48.0, 92.0), 40.0, lights.violet);
    pen.upright(0.0, lights.green);
    pen.upright(136.0 - THICK, lights.blue);
}

fn a(pen: &mut Pen, lights: &Lights) {
    let bar = [(24.0, 72.0), (106.0, 72.0), (106.0, 97.0), (24.0, 97.0)];
    pen.sheet(form(&bar), lights.pink);
    pen.slant((45.0, 0.0), (0.0, TALL), 40.0, lights.violet);
    pen.slant((45.0, 0.0), (90.0, TALL), 40.0, lights.blue);
}
