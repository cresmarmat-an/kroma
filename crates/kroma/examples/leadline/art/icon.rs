//! The few signs of the app, drawn as lines around a middle.

use kroma::{Color, Painter, Path, Point};

use super::brush::at;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Icon {
    Waves,
    Torch,
    Home,
    Credits,
    Down,
    Along,
    Back,
    Up,
    Tick,
}

/// Draws a sign in a square of `size`.
pub fn draw(paint: &mut Painter, icon: Icon, middle: Point, size: f32, color: Color) {
    let put = |x: f32, y: f32| at(middle.x + x * size, middle.y + y * size);
    let lines = |points: &[(f32, f32)]| {
        points.iter().skip(1).fold(
            Path::new().move_to(put(points[0].0, points[0].1)),
            |path, point| path.line_to(put(point.0, point.1)),
        )
    };
    let sign = match icon {
        Icon::Waves => [-0.27, 0.0, 0.27].into_iter().fold(Path::new(), |path, y| {
            path.move_to(put(-0.42, y))
                .curve_to(put(-0.3, y - 0.16), put(-0.16, y - 0.16), put(-0.02, y))
                .curve_to(put(0.12, y + 0.16), put(0.26, y + 0.16), put(0.42, y))
        }),
        // A diver's torch, held upright: the head, the grip with its switch, and the light.
        Icon::Torch => lines(&[
            (-0.24, -0.16),
            (0.24, -0.16),
            (0.12, 0.06),
            (0.12, 0.44),
            (-0.12, 0.44),
            (-0.12, 0.06),
        ])
        .close()
        .and(&lines(&[(0.0, 0.14), (0.0, 0.24)]))
        .and(&lines(&[(0.0, -0.3), (0.0, -0.44)]))
        .and(&lines(&[(-0.22, -0.29), (-0.31, -0.4)]))
        .and(&lines(&[(0.22, -0.29), (0.31, -0.4)])),
        Icon::Home => Path::circle(middle, size * 0.19)
            .and(&lines(&[(0.0, -0.44), (0.0, -0.3)]))
            .and(&lines(&[(0.0, 0.3), (0.0, 0.44)]))
            .and(&lines(&[(-0.44, 0.0), (-0.3, 0.0)]))
            .and(&lines(&[(0.3, 0.0), (0.44, 0.0)])),
        Icon::Credits => {
            let corner = put(-0.42, -0.28);
            let body = kroma::Area::new(corner.x, corner.y, size * 0.84, size * 0.64);
            Path::rounded(body, [size * 0.13; 4])
                .and(&Path::circle(put(0.0, 0.04), size * 0.17))
                .and(&lines(&[
                    (-0.16, -0.28),
                    (-0.1, -0.41),
                    (0.1, -0.41),
                    (0.16, -0.28),
                ]))
        }
        Icon::Down => lines(&[(0.0, -0.42), (0.0, 0.42)]).and(&lines(&[
            (-0.32, 0.1),
            (0.0, 0.42),
            (0.32, 0.1),
        ])),
        Icon::Up => lines(&[(0.0, 0.42), (0.0, -0.42)]).and(&lines(&[
            (-0.32, -0.1),
            (0.0, -0.42),
            (0.32, -0.1),
        ])),
        Icon::Along => lines(&[(-0.42, 0.0), (0.42, 0.0)]).and(&lines(&[
            (0.1, -0.32),
            (0.42, 0.0),
            (0.1, 0.32),
        ])),
        Icon::Back => lines(&[(0.42, 0.0), (-0.42, 0.0)]).and(&lines(&[
            (-0.1, -0.32),
            (-0.42, 0.0),
            (-0.1, 0.32),
        ])),
        Icon::Tick => lines(&[(-0.3, 0.02), (-0.08, 0.26), (0.34, -0.24)]),
    };
    paint.stroke(&sign, size * 0.085, color);
}
