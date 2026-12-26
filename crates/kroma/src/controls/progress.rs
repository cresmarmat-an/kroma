//! How far something has come.

use std::f32::consts::TAU;
use std::rc::Rc;

use kroma_core::element::Element;
use kroma_core::geometry::Area;
use kroma_core::layout::{BoxLayout, Length};
use kroma_core::look::State;
use kroma_core::paint::Painter;
use kroma_core::path::{Path, Stroke};
use kroma_core::semantics::{Role, Value};

use super::Response;
use crate::Ui;

const BAR: f32 = 6.0;
const RING: f32 = 20.0;
const RING_LINE: f32 = 2.5;
/// Seconds that the ring takes for one turn.
const TURN: f32 = 0.9;

impl<'b> Ui<'_, 'b> {
    /// Adds a bar that fills from 0 to 1. The label is what a screen reader says.
    pub fn progress(&mut self, label: impl AsRef<str>, done: f32) -> Response<'_, 'b> {
        let layout = BoxLayout {
            width: Length::Fill(1.0),
            height: BAR.into(),
            ..BoxLayout::default()
        };
        let element = self.builder.add(Element {
            layout,
            look: Rc::new(bar_look),
            value: Some(Value {
                now: if done.is_nan() {
                    0.0
                } else {
                    done.clamp(0.0, 1.0)
                },
                min: 0.0,
                max: 1.0,
            }),
            ..Element::new("progress", Role::Progress, label.as_ref())
        });
        Response {
            builder: self.builder,
            element,
        }
    }

    /**
        Adds a ring that turns while something takes a while, and nobody knows how long. The
        window can't rest as long as it shows. It stands still for people who turned movement off.
    */
    pub fn busy(&mut self, label: impl AsRef<str>) -> Response<'_, 'b> {
        self.builder.animate();
        let turned = self.builder.now() as f32 / TURN;
        let layout = BoxLayout {
            width: RING.into(),
            height: RING.into(),
            ..BoxLayout::default()
        };
        let look = move |paint: &mut Painter, state: &State| ring_look(paint, state, turned);
        let element = self.builder.add(Element {
            layout,
            look: Rc::new(look),
            ..Element::new("busy", Role::Progress, label.as_ref())
        });
        Response {
            builder: self.builder,
            element,
        }
    }
}

fn bar_look(paint: &mut Painter, state: &State) {
    let theme = state.theme;
    let radius = state.area.height / 2.0;
    let track = theme.control.mix(theme.text, 0.14);
    paint.rounded(state.area, radius, track);
    let done = state.value.map_or(0.0, |value| value.fraction());
    if done > 0.0 {
        let filled = Area {
            // Shorter than it is high, a bar with round ends would look like a bent one.
            width: (state.area.width * done).max(state.area.height),
            ..state.area
        };
        paint.rounded(filled, radius, theme.accent);
    }
}

fn ring_look(paint: &mut Painter, state: &State, turned: f32) {
    let theme = state.theme;
    let center = state.area.center();
    let radius = state.area.width.min(state.area.height) / 2.0 - RING_LINE;
    let whole = Path::circle(center, radius);
    paint.stroke(&whole, RING_LINE, theme.text.alpha(0.14));
    let start = turned.fract() * TAU.to_degrees();
    let part = Path::arc(center, radius, start, start + 100.0);
    paint.stroke(&part, Stroke::new(RING_LINE), theme.accent);
}
