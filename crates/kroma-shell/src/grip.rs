//! Keeps hold of what is dragged while the mouse is outside the window.

use kroma_core::input::{Event, Pointer};

/**
    Whether a mouse button is down. On X11, the mouse leaves a window even while a button holds on
    to something in it, and where it moves to still arrives. Only letting go ends that.
*/
#[derive(Debug, Default)]
pub(crate) struct Grip {
    holds: bool,
    is_outside: bool,
}

impl Grip {
    /// Puts off the news that the mouse left until its buttons are up.
    pub fn sort(&mut self, news: Vec<Event>) -> Vec<Event> {
        let mut sorted = Vec::with_capacity(news.len());
        for event in news {
            match event {
                Event::Down(Pointer::Mouse) | Event::MiddleDown => self.holds = true,
                Event::Left(Pointer::Mouse) if self.holds => {
                    self.is_outside = true;
                    continue;
                }
                _ => {}
            }
            let lets_go = matches!(event, Event::Up(Pointer::Mouse) | Event::MiddleUp);
            sorted.push(event);
            if lets_go {
                self.holds = false;
                if std::mem::take(&mut self.is_outside) {
                    sorted.push(Event::Left(Pointer::Mouse));
                }
            }
        }
        sorted
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kroma_core::geometry::Point;

    const DOWN: Event = Event::Down(Pointer::Mouse);
    const UP: Event = Event::Up(Pointer::Mouse);
    const LEFT: Event = Event::Left(Pointer::Mouse);

    fn sort(news: Vec<Event>) -> Vec<Event> {
        Grip::default().sort(news)
    }

    #[test]
    fn what_is_held_stays_held_outside_the_window() {
        let outside = Event::Moved(Pointer::Mouse, Point::new(-40.0, 5.0));
        let news = vec![DOWN, LEFT, outside.clone(), UP];
        assert_eq!(sort(news), [DOWN, outside, UP, LEFT]);
    }

    #[test]
    fn a_mouse_that_holds_nothing_leaves_at_once() {
        assert_eq!(sort(vec![LEFT]), [LEFT]);
        assert_eq!(sort(vec![DOWN, UP, LEFT]), [DOWN, UP, LEFT]);
    }
}
