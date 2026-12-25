//! A color wheel with 120 buttons, none of them a box.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use kroma::{Color, Painter, Path, Point, Role, State, Ui, rgb};

/// What is in the middle before anything is chosen.
const YELLOW: Color = rgb(0xffc928);
const SIZE: f32 = 640.0;
const MIDDLE: Point = Point::new(SIZE / 2.0, SIZE / 2.0);
const HUES: usize = 24;
const DEGREES_EACH: f32 = 360.0 / HUES as f32;
/// Lightness and chroma of each ring, from the middle outwards.
const RINGS: [(f32, f32); 5] = [
    (0.93, 0.045),
    (0.84, 0.10),
    (0.74, 0.165),
    (0.62, 0.20),
    (0.46, 0.15),
];
/// The empty middle, and how wide a ring is.
const HOLE: f32 = 104.0;
const RING: f32 = 42.0;
/// Empty space between two colors: along a ring's edge, and in degrees.
const GAP: f32 = 1.5;
const DEGREES_GAP: f32 = 0.5;
/// How far inside a color the line of a chosen one runs, and its width.
const INSIDE: f32 = 5.0;
const LINE: f32 = 3.0;

fn main() -> kroma::Result {
    let mut chosen = YELLOW;
    kroma::app("Color wheel")
        .size(SIZE + 48.0, SIZE + 48.0)
        .run(move |ui| {
            ui.column(|ui| {
                for ring in 0..RINGS.len() {
                    for hue in 0..HUES {
                        if let Some(color) =
                            swatch(ui, ring, hue, chosen)
                        {
                            chosen = color;
                        }
                    }
                }
                middle(ui, chosen);
            })
            .width(SIZE)
            .height(SIZE);
        })
}

/**
    One color, which it hands back when it is clicked. The control is as
    large as the wheel, but only its slice reacts.
*/
fn swatch(
    ui: &mut Ui,
    ring: usize,
    hue: usize,
    chosen: Color,
) -> Option<Color> {
    let (lightness, chroma) = RINGS[ring];
    let from = hue as f32 * DEGREES_EACH;
    let color = from_oklch(lightness, chroma, from);
    let form = slice(ring, from, 0.0);
    let (shape, line) = (form.clone(), slice(ring, from, INSIDE));
    let picked = color == chosen;
    let mut clicked = false;
    ui.at(0.0, 0.0, |ui| {
        clicked = ui
            .custom(Role::Button, hex(color))
            .size(SIZE, SIZE)
            .draw(move |paint: &mut Painter, swatch: &State| {
                let (x, y) = (swatch.area.x, swatch.area.y);
                paint.fill(&shape.clone().moved(x, y), color);
                // Under the mouse, the line is there but faint.
                let strength = if picked {
                    1.0
                } else {
                    0.5 * swatch.hover_amount
                };
                let ink = color.readable_text().alpha(strength);
                paint.stroke(&line.clone().moved(x, y), LINE, ink);
            })
            .form(form)
            .clicked();
    });
    clicked.then_some(color)
}

/**
    The form of one color, made smaller by the same distance on every
    side. Near the middle that takes more degrees than further out.
*/
fn slice(ring: usize, from: f32, inside: f32) -> Path {
    let inner = HOLE + RING * ring as f32 + GAP + inside;
    let outer = HOLE + RING * (ring + 1) as f32 - GAP - inside;
    let ends = |radius: f32| {
        let space =
            DEGREES_GAP + (inside / radius).asin().to_degrees();
        (from + space, from + DEGREES_EACH - space)
    };
    let ((start, end), (near_start, near_end)) =
        (ends(outer), ends(inner));
    Path::arc(MIDDLE, outer, start, end)
        .arc_around(MIDDLE, inner, near_end, near_start)
        .close()
}

/// The chosen color, with its number written on it.
fn middle(ui: &mut Ui, chosen: Color) {
    ui.at(0.0, 0.0, |ui| {
        ui.custom(Role::Text, hex(chosen)).size(SIZE, SIZE).draw(
            move |paint: &mut Painter, disk: &State| {
                paint.circle(disk.area.center(), HOLE - 14.0, chosen);
                paint.lettered(26.0, 650.0, |paint| {
                    paint.text(
                        disk.area,
                        disk.label,
                        chosen.readable_text(),
                    );
                });
            },
        );
    });
}

fn hex(color: Color) -> String {
    let byte = |part: f32| (part * 255.0).round() as u8;
    format!(
        "#{:02x}{:02x}{:02x}",
        byte(color.red),
        byte(color.green),
        byte(color.blue)
    )
}

/**
    Makes a color from how light, how colorful and which hue it is.
    Unlike with red, green and blue, equal steps look equal. The numbers
    are those of the Oklab color space.
*/
fn from_oklch(lightness: f32, chroma: f32, hue: f32) -> Color {
    let (b, a) = hue.to_radians().sin_cos();
    let (a, b) = (a * chroma, b * chroma);
    let long =
        (lightness + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let middle =
        (lightness - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let short =
        (lightness - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    let part = |linear: f32| {
        let linear = linear.clamp(0.0, 1.0);
        if linear <= 0.003_130_8 {
            12.92 * linear
        } else {
            1.055 * linear.powf(1.0 / 2.4) - 0.055
        }
    };
    Color {
        red: part(
            4.076_741_7 * long - 3.307_711_6 * middle
                + 0.230_969_94 * short,
        ),
        green: part(
            -1.268_438 * long + 2.609_757_4 * middle
                - 0.341_319_4 * short,
        ),
        blue: part(
            -0.004_196_086_3 * long - 0.703_418_6 * middle
                + 1.707_614_7 * short,
        ),
        opacity: 1.0,
    }
}
