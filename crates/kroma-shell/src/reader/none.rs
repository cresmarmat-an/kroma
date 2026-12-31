//! Stands in on systems where Kroma can't talk to the screen reader yet.

use kroma_core::engine::Engine;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::window::{Window, WindowId};

use super::{Message, Request};

/// Never arrives.
#[derive(Debug)]
pub(crate) enum ReaderMessage {}

pub(crate) struct ScreenReader;

impl ScreenReader {
    pub fn new(_: &ActiveEventLoop, _: &Window, _: EventLoopProxy<Message>) -> Self {
        Self
    }

    pub fn window_changed(&mut self, _: &Window, _: &WindowEvent) {}

    pub fn update(&mut self, _: &Engine, _: &str) {}

    pub fn window_of(message: &ReaderMessage) -> WindowId {
        match *message {}
    }

    pub fn read(message: &ReaderMessage, _: &Engine) -> Option<Request> {
        match *message {}
    }
}
