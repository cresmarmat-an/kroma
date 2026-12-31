//! Screen readers on Windows, macOS and Linux.

use accesskit_winit::{Adapter, Event, WindowEvent as ReaderEvent};
use kroma_core::engine::Engine;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::window::{Window, WindowId};

use super::{Message, Request, describe};

/// Arrives when a screen reader wants something.
pub(crate) type ReaderMessage = Event;

pub(crate) struct ScreenReader(Adapter);

impl ScreenReader {
    /// Connects a window that hasn't been shown yet.
    pub fn new(events: &ActiveEventLoop, window: &Window, proxy: EventLoopProxy<Message>) -> Self {
        Self(Adapter::with_event_loop_proxy(events, window, proxy))
    }

    /// Passes on that the window moved, resized or got the focus.
    pub fn window_changed(&mut self, window: &Window, event: &WindowEvent) {
        self.0.process_event(window, event);
    }

    /// Describes the window again, if anyone listens.
    pub fn update(&mut self, engine: &Engine, title: &str) {
        self.0
            .update_if_active(|| describe::describe(engine, title));
    }

    /// The window that a message is about.
    pub fn window_of(message: &ReaderMessage) -> WindowId {
        message.window_id
    }

    /// What a message asks for.
    pub fn read(message: &ReaderMessage, engine: &Engine) -> Option<Request> {
        match &message.window_event {
            ReaderEvent::InitialTreeRequested => Some(Request::Describe),
            ReaderEvent::ActionRequested(request) => {
                describe::translate(request, engine).map(Request::Act)
            }
            ReaderEvent::AccessibilityDeactivated => None,
        }
    }
}
