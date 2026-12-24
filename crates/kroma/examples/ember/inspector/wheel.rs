//! A color wheel: hue around it, and how pale the color is from the edge to the middle.

use std::f32::consts::TAU;

use kroma::{Color, Fill, Painter, Point, Role, State, Ui, WHITE};

use crate::colors::{EDGE, QUIET};
use crate::parts::{number, write_right};

const HEIGHT: f32 = 168.0;
const RADIUS: f32 = 78.0;
const STEPS: usize = 12;
/// Below this, a color has no hue worth keeping.
const GRAY: f32 = 0.001;

pub fn wheel(ui: &mut Ui, color: &mut Color, width: f32) {
    let (mut hue, mut depth, mut light) = parts(*color);
    let middle = Point::new(width / 2.0, HEIGHT / 2.0);
    let mut wheel = ui.custom(Role::Slider, "Color wheel").size(width, HEIGHT);
    if let Some(held) = wheel.held_at() {
        let (across, down) = (held.x - middle.x, held.y - middle.y);
        hue = (down.atan2(across) / TAU).rem_euclid(1.0);
        depth = (across.hypot(down) / RADIUS).min(1.0);
    }
    let shown = mixed(hue, depth, light);
    wheel.draw(move |paint: &mut Painter, wheel: &State| {
        let center = wheel.area.center();
        let around = (0..=STEPS).map(|step| {
            let at = step as f32 / STEPS as f32;
            (at, mixed(at, 1.0, light))
        });
        paint.circle(center, RADIUS + 3.0, EDGE);
        paint.circle(center, RADIUS, Fill::around(0.0, around));
        let pale = mixed(0.0, 0.0, light);
        paint.circle(
            center,
            RADIUS,
            Fill::outward([(0.0, pale), (1.0, pale.alpha(0.0))]),
        );
        let angle = hue * TAU;
        let place = Point::new(
            center.x + angle.cos() * depth * RADIUS,
            center.y + angle.sin() * depth * RADIUS,
        );
        paint.circle(place, 8.5, kroma::BLACK.alpha(0.45));
        paint.circle(place, 7.5, WHITE);
        paint.circle(place, 5.5, shown);
        write_right(paint, wheel.area, &hex(shown), QUIET);
    });
    number(ui, "Brightness", &mut light, shown, width);
    let next = mixed(hue, depth, light);
    if hex(next) != hex(*color) {
        *color = next;
    }
}

/// How a color is written in most design tools.
fn hex(color: Color) -> String {
    let byte = |part: f32| (part.clamp(0.0, 1.0) * 255.0).round() as u8;
    let [red, green, blue] = [color.red, color.green, color.blue].map(byte);
    format!("#{red:02X}{green:02X}{blue:02X}")
}

/// The hue, how far it is from gray, and how bright it is, all from 0 to 1.
fn parts(color: Color) -> (f32, f32, f32) {
    let Color {
        red, green, blue, ..
    } = color;
    let light = red.max(green).max(blue);
    let spread = light - red.min(green).min(blue);
    if spread < GRAY {
        return (0.0, 0.0, light);
    }
    let sixth = if light == red {
        (green - blue) / spread
    } else if light == green {
        2.0 + (blue - red) / spread
    } else {
        4.0 + (red - green) / spread
    };
    ((sixth / 6.0).rem_euclid(1.0), spread / light, light)
}

fn mixed(hue: f32, depth: f32, light: f32) -> Color {
    let part = |shift: f32| {
        let away = ((hue * 6.0 + shift).rem_euclid(6.0) - 3.0).abs() - 1.0;
        light * (1.0 - depth + depth * away.clamp(0.0, 1.0))
    };
    Color {
        red: part(0.0),
        green: part(4.0),
        blue: part(2.0),
        opacity: 1.0,
    }
}
