//! A compass that is turned with the mouse.

use kroma::{Painter, Path, Point, Role, State, Ui};

use crate::ink::{INK, LINE, MAGENTA, MEDIUM, PAPER, QUIET, SMALL};
use crate::parts::{Side, Type, write};

const SIDE: f32 = 104.0;
const RING: f32 = 38.0;
const POINTS: [(f32, &str); 4] = [(0.0, "N"), (90.0, "E"), (180.0, "S"), (270.0, "W")];

/// Turns `heading`, in degrees clockwise from north. Returns whether it is held.
pub fn compass(ui: &mut Ui, heading: &mut f32) -> bool {
    let mut dial = ui.custom(Role::Slider, "Looks towards").size(SIDE, SIDE);
    let held = dial.held_at();
    if let Some(point) = held {
        let (x, y) = (point.x - SIDE / 2.0, point.y - SIDE / 2.0);
        // Close to the middle, the smallest movement would spin it around.
        if x.hypot(y) > 4.0 {
            *heading = x.atan2(-y).to_degrees().rem_euclid(360.0).round() % 360.0;
        }
    }
    let shown = *heading;
    dial.value(heading, 0.0..=359.0)
        .draw(move |paint: &mut Painter, dial: &State| {
            let middle = dial.area.center();
            let on_ring = |degrees: f32, radius: f32| {
                let (sin, cos) = degrees.to_radians().sin_cos();
                Point::new(middle.x + sin * radius, middle.y - cos * radius)
            };
            paint.circle(middle, RING, PAPER);
            let edge = LINE.mix(QUIET, dial.hover_amount);
            paint.stroke(&Path::circle(middle, RING), 1.0, edge);
            for tick in 0..24 {
                let degrees = tick as f32 * 15.0;
                let inner = if tick % 6 == 0 { 7.0 } else { 4.0 };
                let (from, to) = (on_ring(degrees, RING), on_ring(degrees, RING - inner));
                paint.line(from, to, 1.0, QUIET);
            }
            for (degrees, words) in POINTS {
                let at = on_ring(degrees, RING + 8.5);
                write(
                    paint,
                    at,
                    words,
                    Type::new(SMALL, MEDIUM),
                    QUIET,
                    Side::Middle,
                );
            }
            // The needle is thick where it points to, as on a real one.
            let half = |tip: f32| {
                [
                    on_ring(shown + tip, RING - 9.0),
                    on_ring(shown + tip + 90.0, 4.6),
                    on_ring(shown + tip - 90.0, 4.6),
                ]
            };
            paint.fill(&Path::polygon(&half(180.0)), LINE.mix(QUIET, 0.4));
            let color = MAGENTA.mix(INK, 0.25 * dial.press_amount);
            paint.fill(&Path::polygon(&half(0.0)), color);
            paint.circle(middle, 2.0, PAPER);
        });
    held.is_some()
}
