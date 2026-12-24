//! Tells a double click from two clicks.

use std::time::{Duration, Instant};

use kroma_core::geometry::Point;
use kroma_core::input::{Event, Pointer};

/// Clicks further apart than this, in time or in logical pixels, have nothing to do with each
/// other. Windows uses the same time.
const LONGEST_PAUSE: Duration = Duration::from_millis(500);
const LONGEST_WAY: f32 = 4.0;

/// The last click of the mouse.
#[derive(Default)]
pub(crate) struct Clicks {
    position: Point,
    last: Option<(Instant, Point, u32)>,
}

impl Clicks {
    /// Follows the mouse, and marks clicks that belong to the one before.
    pub fn count(&mut self, event: Event, now: Instant) -> Event {
        match event {
            Event::Moved(Pointer::Mouse, position) => self.position = position,
            Event::Down(Pointer::Mouse) => {
                let count = 1 + self.last.map_or(0, |(when, place, count)| {
                    let way = (self.position.x - place.x).hypot(self.position.y - place.y);
                    let belongs = now - when <= LONGEST_PAUSE && way <= LONGEST_WAY;
                    if belongs { count } else { 0 }
                });
                self.last = Some((now, self.position, count));
                if count > 1 {
                    return Event::DownAgain(Pointer::Mouse, count);
                }
            }
            _ => {}
        }
        event
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOWN: Event = Event::Down(Pointer::Mouse);

    #[test]
    fn only_quick_clicks_in_one_place_belong_together() {
        let mut clicks = Clicks::default();
        let start = Instant::now();
        let at = |milliseconds| start + Duration::from_millis(milliseconds);
        assert_eq!(clicks.count(DOWN, at(0)), DOWN);
        assert_eq!(
            clicks.count(DOWN, at(200)),
            Event::DownAgain(Pointer::Mouse, 2)
        );
        assert_eq!(
            clicks.count(DOWN, at(400)),
            Event::DownAgain(Pointer::Mouse, 3)
        );
        assert_eq!(clicks.count(DOWN, at(1000)), DOWN);
        clicks.count(
            Event::Moved(Pointer::Mouse, Point::new(50.0, 0.0)),
            at(1010),
        );
        assert_eq!(clicks.count(DOWN, at(1020)), DOWN);
    }
}
