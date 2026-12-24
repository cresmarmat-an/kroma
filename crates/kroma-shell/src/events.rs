//! Translates the window library's events into Kroma's.

use kroma_core::geometry::Point;
use kroma_core::input::{Event, Key, Pointer};
use winit::dpi::PhysicalPosition;
use winit::event::{
    ElementState, KeyEvent, MouseButton, MouseScrollDelta, Touch, TouchPhase, WindowEvent,
};
use winit::keyboard::{Key as WindowKey, NamedKey};

/// What a window event means to the elements. One touch can mean two things.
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
        WindowEvent::MouseWheel { delta, .. } => vec![translate_wheel(*delta, scale, shift)],
        WindowEvent::Touch(touch) => translate_touch(touch, scale),
        WindowEvent::KeyboardInput { event, .. } => {
            translate_key(event, shift).into_iter().collect()
        }
        WindowEvent::Focused(false) => vec![Event::Blurred],
        _ => Vec::new(),
    }
}

/// Whether the user let go of Android's Back button, or finished its gesture.
#[cfg(target_os = "android")]
pub(crate) fn is_back(event: &WindowEvent) -> bool {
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

fn translate_key(event: &KeyEvent, shift: bool) -> Option<Event> {
    let WindowKey::Named(name) = &event.logical_key else {
        return None;
    };
    let key = match name {
        NamedKey::Tab => Key::Tab,
        NamedKey::Enter => Key::Enter,
        NamedKey::Space => Key::Space,
        NamedKey::ArrowLeft => Key::Left,
        NamedKey::ArrowRight => Key::Right,
        NamedKey::ArrowUp => Key::Up,
        NamedKey::ArrowDown => Key::Down,
        NamedKey::Home => Key::Home,
        NamedKey::End => Key::End,
        NamedKey::PageUp => Key::PageUp,
        NamedKey::PageDown => Key::PageDown,
        _ => return None,
    };
    // A held Enter would click a button many times a second. Held arrows should keep going.
    if event.repeat && matches!(key, Key::Enter | Key::Space) {
        return None;
    }
    Some(Event::Key {
        key,
        down: event.state == ElementState::Pressed,
        shift,
    })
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
    fn events_elements_do_not_care_about_are_dropped() {
        assert!(translate(&WindowEvent::Focused(true), 1.0, false).is_empty());
    }
}
