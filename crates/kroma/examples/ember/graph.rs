//! The node graph in the middle. Nodes can be dragged, and their wires follow.

mod node;

use kroma::{Area, Fill, Painter, Path, Point, Role, State, Stroke, Ui};

use crate::app::{LENGTH, Moment};
use crate::colors::{CANVAS, EDGE};
use crate::effect::Effect;
use node::{Kind, NODES};

const GRID: f32 = 24.0;
/// How fast the lights on the wires run, in wires per second.
const FLOW: f32 = 0.5;

/// Where the nodes are, and which one is chosen.
pub struct Graph {
    places: [Point; NODES.len()],
    chosen: usize,
}

impl Default for Graph {
    fn default() -> Self {
        Self {
            places: NODES.map(|kind| kind.first_place()),
            chosen: 3,
        }
    }
}

impl Graph {
    pub fn show(&mut self, ui: &mut Ui, effect: &Effect, moment: Moment) {
        let window = ui.window_size();
        let wires: Vec<Wire> = node::WIRES
            .iter()
            .map(|&(from, to, port)| Wire {
                from: NODES[from].out_port(self.places[from]),
                to: NODES[to].in_port(self.places[to], port),
                kinds: (NODES[from], NODES[to]),
            })
            .collect();
        ui.at(0.0, 0.0, |ui| {
            ui.custom(Role::Image, "Node graph")
                .size(window.width, window.height)
                .draw(move |paint: &mut Painter, canvas: &State| {
                    draw_canvas(paint, canvas.area);
                    for wire in &wires {
                        wire.draw(paint, canvas.area, moment.time);
                    }
                });
        });
        // The chosen node comes last, so it lies on top of the others.
        let mut order: Vec<usize> = (0..NODES.len()).collect();
        order.sort_by_key(|index| *index == self.chosen);
        for index in order {
            let kind = NODES[index];
            let place = self.places[index];
            ui.key(index).at(place.x, place.y, |ui| {
                let size = kind.size();
                let chosen = self.chosen == index;
                let mut node = ui
                    .custom(Role::Button, kind.name())
                    .size(size.width, size.height);
                self.places[index].x += node.dragged_across();
                self.places[index].y -= node.dragged_up();
                if node.held_at().is_some() {
                    self.chosen = index;
                }
                let effect = *effect;
                node.draw(move |paint: &mut Painter, node: &State| {
                    kind.draw(paint, node, &effect, moment, chosen);
                });
            });
        }
    }
}

/// A connection between two nodes, in the canvas's own coordinates.
struct Wire {
    from: Point,
    to: Point,
    kinds: (Kind, Kind),
}

impl Wire {
    fn draw(&self, paint: &mut Painter, canvas: Area, time: f32) {
        let onto = |point: Point| Point::new(canvas.x + point.x, canvas.y + point.y);
        let (from, to) = (onto(self.from), onto(self.to));
        let pull = ((to.x - from.x).abs() * 0.5).clamp(36.0, 120.0);
        let (leave, arrive) = (
            Point::new(from.x + pull, from.y),
            Point::new(to.x - pull, to.y),
        );
        let path = Path::new().move_to(from).curve_to(leave, arrive, to);
        let color = self.kinds.0.color();
        paint.stroke(&path, Stroke::new(6.0), CANVAS);
        let fade = Fill::straight(
            0.0,
            [(0.0, color), (1.0, color.mix(self.kinds.1.color(), 0.6))],
        );
        paint.stroke(&path, Stroke::new(2.0), fade);
        // Three lights run along each wire, so the eye sees which way it goes.
        for light in 0..3 {
            let along = (time / LENGTH * FLOW * 4.0 + light as f32 / 3.0).fract();
            let place = on_curve([from, leave, arrive, to], along);
            paint.circle(place, 5.0, color.alpha(0.22));
            paint.circle(place, 2.4, color.mix(kroma::WHITE, 0.55));
        }
    }
}

/// A point on a cubic curve, from its start at 0 to its end at 1.
fn on_curve([a, b, c, d]: [Point; 4], along: f32) -> Point {
    let rest = 1.0 - along;
    let shares = [
        rest * rest * rest,
        3.0 * rest * rest * along,
        3.0 * rest * along * along,
        along * along * along,
    ];
    let sum = |axis: fn(Point) -> f32| {
        let points = [a, b, c, d].into_iter().zip(shares);
        points.map(|(point, share)| axis(point) * share).sum()
    };
    Point::new(sum(|point| point.x), sum(|point| point.y))
}

fn draw_canvas(paint: &mut Painter, area: Area) {
    paint.rect(area, CANVAS);
    let across = (area.width / GRID) as usize;
    let down = (area.height / GRID) as usize;
    for column in 0..across {
        for row in 0..down {
            let x = area.x + (column as f32 + 0.5) * GRID;
            let y = area.y + (row as f32 + 0.5) * GRID;
            paint.circle((x, y), 1.0, EDGE.alpha(0.55));
        }
    }
}
