//! Picks a number from a range.

use std::ops::RangeInclusive;
use std::rc::Rc;

use kroma_core::color::WHITE;
use kroma_core::element::Element;
use kroma_core::geometry::{Area, Point};
use kroma_core::input::Sense;
use kroma_core::layout::BoxLayout;
use kroma_core::look::State;
use kroma_core::paint::Painter;
use kroma_core::semantics::{Role, Value};
use kroma_core::style::Shadow;

use super::Response;
use crate::Ui;

const WIDTH: f32 = 180.0;
const HEIGHT: f32 = 24.0;
const TRACK_HEIGHT: f32 = 4.0;
const HANDLE_RADIUS: f32 = 8.0;
/// How much the handle grows under the mouse.
const HANDLE_GROWTH: f32 = 1.5;
/// An arrow key moves this share of the range.
pub(super) const KEY_STEP: f32 = 0.05;

impl<'b> Ui<'_, 'b> {
    /// Adds a slider. The label is what a screen reader says, so show it beside the slider too.
    pub fn slider(
        &mut self,
        label: impl AsRef<str>,
        value: &mut f32,
        range: RangeInclusive<f32>,
    ) -> Response<'_, 'b> {
        let limits = Value {
            now: *value,
            min: *range.start(),
            max: *range.end(),
        };
        let layout = BoxLayout {
            width: WIDTH.into(),
            height: HEIGHT.into(),
            ..BoxLayout::default()
        };
        let element = self.builder.add(Element {
            layout,
            look: Rc::new(slider_look),
            sense: Sense::Drag,
            value: Some(limits),
            ..Element::new("slider", Role::Slider, label.as_ref())
        });
        let interaction = self.builder.interaction(element);
        let travel = self
            .builder
            .last_area(element)
            .map_or(WIDTH, |area| area.width);
        let travel = (travel - HANDLE_RADIUS * 2.0).max(1.0);
        let moved = interaction.dragged.x / travel + interaction.steps * KEY_STEP;
        *value = adjust(limits, interaction.set, moved);
        self.builder.set_changed(element, *value != limits.now);
        self.builder.set_value(
            element,
            Value {
                now: *value,
                ..limits
            },
        );
        Response {
            builder: self.builder,
            element,
        }
    }
}

/// The new number after it was set, then moved by a share of its range.
pub(super) fn adjust(limits: Value, set: Option<f32>, moved: f32) -> f32 {
    let Value { now, min, max } = limits;
    let start = set.filter(|value| !value.is_nan()).unwrap_or(now);
    // Written out because `clamp` panics when an app passes a range that runs backwards.
    (start + moved * (max - min)).min(max).max(min)
}

fn slider_look(paint: &mut Painter, state: &State) {
    let (theme, area) = (state.theme, state.area);
    let middle = area.center().y;
    let track = Area::new(
        area.x + HANDLE_RADIUS,
        middle - TRACK_HEIGHT / 2.0,
        (area.width - HANDLE_RADIUS * 2.0).max(0.0),
        TRACK_HEIGHT,
    );
    let filled = track.width * state.value.map_or(0.0, |value| value.fraction());
    paint.rounded(
        track,
        TRACK_HEIGHT / 2.0,
        theme.control.mix(theme.text, 0.18),
    );
    paint.rounded(
        Area {
            width: filled,
            ..track
        },
        TRACK_HEIGHT / 2.0,
        theme.accent,
    );

    let center = Point::new(track.x + filled, middle);
    let grown = state.hover_amount.max(state.press_amount) * HANDLE_GROWTH;
    let radius = HANDLE_RADIUS - HANDLE_GROWTH + grown;
    let handle = Area::new(
        center.x - radius,
        center.y - radius,
        radius * 2.0,
        radius * 2.0,
    );
    paint.shadow(
        handle,
        radius,
        Shadow {
            color: theme.shadow(),
            drop: 1.0,
            blur: 4.0,
        },
    );
    paint.circle(center, radius, WHITE);
    // On a light background the shadow alone would hardly show where the handle ends.
    let edge = theme.outline.mix(theme.text, 0.25);
    paint.outline(handle, radius, 1.0, edge);
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMITS: Value = Value {
        now: 5.0,
        min: 0.0,
        max: 10.0,
    };

    #[test]
    fn numbers_stay_in_range() {
        assert_eq!(adjust(LIMITS, None, 0.1), 6.0);
        assert_eq!(adjust(LIMITS, None, 9.0), 10.0);
        assert_eq!(adjust(LIMITS, Some(f32::NEG_INFINITY), 0.0), 0.0);
        assert_eq!(adjust(LIMITS, Some(f32::NAN), 0.0), 5.0);
    }

    #[test]
    fn a_backwards_range_does_not_crash() {
        let backwards = Value {
            now: 5.0,
            min: 10.0,
            max: 0.0,
        };
        assert_eq!(adjust(backwards, None, 0.0), 10.0);
    }
}
