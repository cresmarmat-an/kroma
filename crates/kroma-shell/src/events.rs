//! Translates the window library's events into Kroma's.

use kroma_core::geometry::Point;
use kroma_core::input::{Event, Pointer};
use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, Touch, TouchPhase, WindowEvent};

use crate::keyboard;

/// What a window event means to the elements, except for keys. One touch can mean two things.
pub(crate) fn translate(event: &WindowEvent, scale: f64, shift: bool) -> Vec<Event> {
    match event {
        WindowEvent::CursorMoved { position, .. } => {
            vec![Event::Moved(Pointer::Mouse, logical(*position, scale))]
        }
        WindowEvent::CursorLeft { .. } => vec![Event::Left(Pointer::Mouse)],
        WindowEvent::MouseInput {
            state,
            button: MouseButton::Left,
            ..
        } => vec![match state {
            ElementState::Pressed => Event::Down(Pointer::Mouse),
            ElementState::Released => Event::Up(Pointer::Mouse),
        }],
        WindowEvent::MouseInput {
            state,
            button: MouseButton::Middle,
            ..
        } => vec![match state {
            ElementState::Pressed => Event::MiddleDown,
            ElementState::Released => Event::MiddleUp,
        }],
        WindowEvent::MouseInput {
            state: ElementState::Released,
            button: MouseButton::Right,
            ..
        } => vec![Event::MenuAsked { by_mouse: true }],
        WindowEvent::DroppedFile(file) => vec![Event::Dropped(file.clone())],
        WindowEvent::MouseWheel { delta, .. } => vec![translate_wheel(*delta, scale, shift)],
        WindowEvent::Touch(touch) => translate_touch(touch, scale),
        WindowEvent::Ime(ime) => keyboard::translate_composed(ime).into_iter().collect(),
        WindowEvent::Focused(false) => vec![Event::Blurred],
        _ => Vec::new(),
    }
}

/// Whether the user let go of Android's Back button, or finished its gesture.
#[cfg(target_os = "android")]
pub(crate) fn is_back(event: &WindowEvent) -> bool {
    use winit::keyboard::{Key as WindowKey, NamedKey};
    matches!(
        event,
        WindowEvent::KeyboardInput { event, .. }
            if event.logical_key == WindowKey::Named(NamedKey::BrowserBack)
                && event.state == ElementState::Released
    )
}

fn logical(position: PhysicalPosition<f64>, scale: f64) -> Point {
    Point::new((position.x / scale) as f32, (position.y / scale) as f32)
}

/// One click of a wheel moves this far, in logical pixels. It is about three lines of text.
const WHEEL_STEP: f32 = 56.0;

fn translate_wheel(delta: MouseScrollDelta, scale: f64, shift: bool) -> Event {
    let (x, y, smooth) = match delta {
        MouseScrollDelta::LineDelta(x, y) => (x * WHEEL_STEP, y * WHEEL_STEP, false),
        MouseScrollDelta::PixelDelta(moved) => {
            let Point { x, y } = logical(moved, scale);
            (x, y, true)
        }
    };
    // A wheel turned with Shift held goes across. The system reports how the content moves.
    let distance = if shift && x == 0.0 {
        Point::new(-y, 0.0)
    } else {
        Point::new(-x, -y)
    };
    Event::Scrolled { distance, smooth }
}

fn translate_touch(touch: &Touch, scale: f64) -> Vec<Event> {
    let finger = Pointer::Finger(touch.id);
    let moved = Event::Moved(finger, logical(touch.location, scale));
    match touch.phase {
        TouchPhase::Started => vec![moved, Event::Down(finger)],
        TouchPhase::Moved => vec![moved],
        TouchPhase::Ended => vec![moved, Event::Up(finger)],
        TouchPhase::Cancelled => vec![Event::Left(finger)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use winit::event::DeviceId;

    #[test]
    fn a_touch_places_the_finger_before_it_presses() {
        let touch = Touch {
            device_id: DeviceId::dummy(),
            phase: TouchPhase::Started,
            location: PhysicalPosition::new(30.0, 60.0),
            force: None,
            id: 7,
        };
        let finger = Pointer::Finger(7);
        assert_eq!(
            translate(&WindowEvent::Touch(touch), 2.0, false),
            [
                Event::Moved(finger, Point::new(15.0, 30.0)),
                Event::Down(finger)
            ]
        );
    }

    #[test]
    fn the_middle_button_arrives() {
        let pressed = |state| WindowEvent::MouseInput {
            device_id: DeviceId::dummy(),
            state,
            button: MouseButton::Middle,
        };
        let translated = |state| translate(&pressed(state), 1.0, false);
        assert_eq!(translated(ElementState::Pressed), [Event::MiddleDown]);
        assert_eq!(translated(ElementState::Released), [Event::MiddleUp]);
    }

    #[test]
    fn events_elements_do_not_care_about_are_dropped() {
        assert!(translate(&WindowEvent::Destroyed, 1.0, false).is_empty());
    }
}
