//! What each node is called, where it starts and what it shows.

use std::f32::consts::{FRAC_PI_2, PI};

use kroma::{Area, Color, Fill, Painter, Path, Point, Shadow, Size, State, Stroke, TextPlace};

use crate::app::Moment;
use crate::colors::{COLORS, CURVES, EDGE, EMBER, FORCES, NUMBERS, PANEL, QUIET, RAISED, TEXT};
use crate::effect::Effect;
use crate::parts::{SEMIBOLD, SMALL, write_right};

const HEADER: f32 = 30.0;
const LINE: f32 = 22.0;
const RADIUS: f32 = 10.0;
const PORT: f32 = 5.0;
/// Distance between the ports on the left of the output.
const BETWEEN_PORTS: f32 = 34.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Spawn,
    Noise,
    Size,
    Colors,
    Sway,
    Output,
}

pub const NODES: [Kind; 6] = [
    Kind::Spawn,
    Kind::Noise,
    Kind::Size,
    Kind::Colors,
    Kind::Sway,
    Kind::Output,
];

/// From which node to which one, and to which of its ports.
pub const WIRES: [(usize, usize, usize); 5] =
    [(1, 4, 0), (0, 5, 0), (2, 5, 1), (4, 5, 2), (3, 5, 3)];

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Spawn => "Spawn",
            Self::Noise => "Noise",
            Self::Size => "Size over life",
            Self::Colors => "Color over life",
            Self::Sway => "Turbulence",
            Self::Output => "Output",
        }
    }

    pub fn color(self) -> Color {
        match self {
            Self::Spawn => NUMBERS,
            Self::Noise | Self::Sway => FORCES,
            Self::Size => CURVES,
            Self::Colors => COLORS,
            Self::Output => EMBER,
        }
    }

    pub fn first_place(self) -> Point {
        match self {
            Self::Spawn => Point::new(228.0, 16.0),
            Self::Noise => Point::new(24.0, 256.0),
            Self::Size => Point::new(24.0, 108.0),
            Self::Colors => Point::new(150.0, 432.0),
            Self::Sway => Point::new(236.0, 262.0),
            Self::Output => Point::new(446.0, 60.0),
        }
    }

    pub fn size(self) -> Size {
        match self {
            Self::Spawn => Size::new(162.0, HEADER + LINE * 2.0 + 10.0),
            Self::Noise => Size::new(168.0, HEADER + 118.0),
            Self::Size => Size::new(168.0, HEADER + 92.0),
            Self::Colors => Size::new(246.0, HEADER + 76.0),
            Self::Sway => Size::new(162.0, HEADER + LINE * 3.0 + 10.0),
            Self::Output => Size::new(306.0, 446.0),
        }
    }

    pub fn out_port(self, place: Point) -> Point {
        Point::new(place.x + self.size().width, place.y + HEADER / 2.0)
    }

    pub fn in_port(self, place: Point, port: usize) -> Point {
        let first = if self == Self::Output {
            HEADER + 24.0
        } else {
            HEADER + LINE / 2.0 + 4.0
        };
        Point::new(place.x, place.y + first + port as f32 * BETWEEN_PORTS)
    }

    fn in_ports(self) -> usize {
        match self {
            Self::Output => 4,
            Self::Sway => 1,
            _ => 0,
        }
    }

    pub fn draw(
        self,
        paint: &mut Painter,
        node: &State,
        effect: &Effect,
        moment: Moment,
        chosen: bool,
    ) {
        let area = node.area;
        let shadow = Shadow {
            color: kroma::BLACK.alpha(0.5),
            drop: 6.0 + 4.0 * node.press_amount,
            blur: 18.0 + 8.0 * node.press_amount,
        };
        paint.shadow(area, RADIUS, shadow);
        paint.rounded(area, RADIUS, PANEL);
        let header = Area {
            height: HEADER,
            ..area
        };
        paint.clipped(header, 0.0, |paint| {
            let tint = Fill::gradient(self.color().alpha(0.30), self.color().alpha(0.06), 0.0);
            paint.rounded(
                Area {
                    height: HEADER + RADIUS,
                    ..area
                },
                RADIUS,
                tint,
            );
        });
        let edge = if chosen {
            EMBER
        } else {
            EDGE.mix(QUIET, node.hover_amount * 0.6)
        };
        paint.outline(area, RADIUS, if chosen { 1.5 } else { 1.0 }, edge);
        paint.lettered(12.0, SEMIBOLD, |paint| {
            let place = area.across(13.0).down(6.5);
            paint.text_at(place, self.name(), TEXT, TextPlace::Start);
        });
        let inside = Area::new(
            area.x + 12.0,
            area.y + HEADER + 6.0,
            area.width - 24.0,
            area.height - HEADER - 16.0,
        );
        self.draw_inside(paint, inside, effect, moment);
        self.draw_ports(paint, area);
    }

    fn draw_inside(self, paint: &mut Painter, inside: Area, effect: &Effect, moment: Moment) {
        let percent = |share: f32| format!("{:.0} %", share * 100.0);
        match self {
            Self::Spawn => lines(
                paint,
                inside,
                &[
                    ("Rate", format!("{:.0} / s", effect.rate * 94.0)),
                    ("Lives for", "1.6 s".to_owned()),
                ],
            ),
            Self::Sway => lines(
                paint,
                inside,
                &[
                    ("Field", "Noise".to_owned()),
                    ("Sway", percent(effect.sway)),
                    ("Rise", percent(effect.rise)),
                ],
            ),
            Self::Noise => draw_noise(paint, inside, effect.sway, moment.time),
            Self::Size => draw_curve(paint, inside, effect),
            Self::Colors => draw_colors(paint, inside, effect),
            Self::Output => {
                let picture = Area {
                    x: inside.x + 4.0,
                    width: inside.width - 4.0,
                    ..inside
                };
                paint.rounded(picture, 8.0, kroma::rgb(0x0b0a09));
                paint.clipped(picture, 8.0, |paint| {
                    effect.draw(paint, picture, moment.time, moment.strength)
                });
                paint.outline(picture, 8.0, 1.0, EDGE.alpha(0.7));
            }
        }
    }

    fn draw_ports(self, paint: &mut Painter, area: Area) {
        let corner = Point::new(area.x, area.y);
        let mut port = |place: Point, color: Color| {
            paint.circle(place, PORT + 2.0, PANEL);
            paint.circle(place, PORT, color);
            paint.circle(place, PORT - 2.5, PANEL);
        };
        if self != Self::Output {
            port(self.out_port(corner), self.color());
        }
        for index in 0..self.in_ports() {
            let from = WIRES
                .iter()
                .find(|(_, to, port)| NODES[*to] == self && *port == index);
            let color = from.map_or(QUIET, |(from, ..)| NODES[*from].color());
            port(self.in_port(corner, index), color);
        }
    }
}

/// Names on the left and what they are on the right.
fn lines(paint: &mut Painter, inside: Area, lines: &[(&str, String)]) {
    paint.lettered(SMALL, 400.0, |paint| {
        for (index, (name, value)) in lines.iter().enumerate() {
            let line = Area {
                height: LINE,
                ..inside.down(index as f32 * LINE + 1.0)
            };
            paint.text_at(line, name, QUIET, TextPlace::Start);
            write_right(paint, line, value, TEXT);
        }
    });
}

/// Rows of flowing lines, wilder the more the effect sways.
fn draw_noise(paint: &mut Painter, inside: Area, sway: f32, time: f32) {
    const ROWS: usize = 9;
    const STEPS: usize = 14;
    paint.rounded(inside, 6.0, RAISED);
    paint.clipped(inside, 6.0, |paint| {
        for row in 0..ROWS {
            let base = inside.y + (row as f32 + 0.5) * inside.height / ROWS as f32;
            let points: Vec<Point> = (0..=STEPS)
                .map(|step| {
                    let across = step as f32 / STEPS as f32;
                    let slow = (across * 5.0 + row as f32 * 0.55 + time * FRAC_PI_2).sin();
                    let fast = (across * 11.0 - row as f32 * 0.9 + time * PI).cos();
                    let swing = (3.0 + 9.0 * sway) * (slow + 0.45 * fast);
                    Point::new(inside.x + across * inside.width, base + swing)
                })
                .collect();
            let light = 0.25 + 0.75 * (row as f32 / ROWS as f32);
            paint.stroke(&Path::smooth(&points), 1.4, FORCES.alpha(light));
        }
    });
}

fn draw_curve(paint: &mut Painter, inside: Area, effect: &Effect) {
    const STEPS: usize = 20;
    paint.rounded(inside, 6.0, RAISED);
    let graph = inside.shrink(8.0);
    let points: Vec<Point> = (0..=STEPS)
        .map(|step| {
            let age = step as f32 / STEPS as f32;
            let height = graph.height * effect.size_at(age) * (0.35 + 0.65 * effect.size);
            Point::new(graph.x + age * graph.width, graph.bottom() - height)
        })
        .collect();
    let curve = Path::smooth(&points);
    let under = curve
        .clone()
        .line_to((graph.right(), graph.bottom()))
        .line_to((graph.x, graph.bottom()))
        .close();
    paint.fill(
        &under,
        Fill::gradient(CURVES.alpha(0.40), CURVES.alpha(0.0), 90.0).over(graph),
    );
    paint.stroke(&curve, Stroke::new(2.0), CURVES);
    for step in [0, 7, STEPS] {
        paint.circle(points[step], 4.0, PANEL);
        paint.circle(points[step], 3.0, CURVES);
    }
}

fn draw_colors(paint: &mut Painter, inside: Area, effect: &Effect) {
    let strip = Area {
        height: 26.0,
        ..inside
    };
    paint.rounded(strip, 6.0, effect.strip());
    paint.outline(strip, 6.0, 1.0, kroma::WHITE.alpha(0.12));
    let last = (effect.colors.len() - 1) as f32;
    for (index, color) in effect.colors.iter().enumerate() {
        let x = strip.x + 6.0 + (strip.width - 12.0) * index as f32 / last;
        let tip = strip.bottom() + 3.0;
        let handle = Path::polygon(&[
            Point::new(x, tip),
            Point::new(x + 5.0, tip + 6.0),
            Point::new(x + 5.0, tip + 16.0),
            Point::new(x - 5.0, tip + 16.0),
            Point::new(x - 5.0, tip + 6.0),
        ]);
        paint.fill(&handle, *color);
        paint.stroke(&handle, 1.0, TEXT.alpha(0.8));
    }
    paint.lettered(SMALL, 400.0, |paint| {
        let words = inside.down(48.0);
        paint.text_at(words, "Young", QUIET, TextPlace::Start);
        write_right(paint, words, "Old", QUIET);
    });
}
