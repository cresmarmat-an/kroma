//! Runs an app without a window, to test it or to take pictures of it.
//!
//! ```no_run
//! # fn main() -> kroma::Result {
//! let mut count = 0;
//! let mut test = kroma::testing::Tester::new(move |ui| {
//!     if ui.button(format!("Clicked {count}")).clicked() {
//!         count += 1;
//!     }
//! });
//! test.click("Clicked 0")?;
//! assert!(test.has("Clicked 1"));
//! test.screenshot()?.save("counter.png")?;
//! # Ok(())
//! # }
//! ```

use std::fmt;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub use kroma_core::engine::Asks;
use kroma_core::engine::{Engine, TIP_DELAY, View, Viewport, WindowKey};
use kroma_core::geometry::{Area, Insets, Point, Size};
use kroma_core::id::Id;
use kroma_core::input::Modifiers;
/// What the mouse, the keyboard and a finger do.
pub use kroma_core::input::{Event, Held, Key, Pointer, Shortcut};
use kroma_core::keys::Keys;
use kroma_core::semantics::SemanticNode;
use kroma_core::text::TextEngine;
use kroma_core::theme::Theme;
use kroma_core::wake::Waker;
pub use kroma_core::window::Catches;
use kroma_render::{Offscreen, RenderError, Scene};
use kroma_text::Text;

use crate::Ui;
use crate::image::{ImageError, write_png};

/// Why a test could not do what it was told.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum TestError {
    /// Nothing on screen has this label.
    NotFound(String),
    /// Nothing can be drawn here.
    Render(RenderError),
}

impl fmt::Display for TestError {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::NotFound(label) => write!(formatter, "nothing on screen is called \"{label}\""),
            Self::Render(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for TestError {}

/// A picture of the window.
pub struct Screenshot {
    /// Width in physical pixels.
    pub width: u32,
    /// Height in physical pixels.
    pub height: u32,
    /// Rows of red, green, blue and opacity bytes.
    pub pixels: Vec<u8>,
}

impl Screenshot {
    /// The red, green, blue and opacity of one pixel, or nothing outside the picture.
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let start = (y as usize * self.width as usize + x as usize) * 4;
        self.pixels.get(start..start + 4)?.try_into().ok()
    }

    /// Writes the picture to a PNG file.
    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), ImageError> {
        write_png(path.as_ref(), self.width, self.height, &self.pixels)
    }
}

/// An app that runs in memory.
pub struct Tester {
    engine: Engine,
    /// The window that the test works with.
    window: WindowKey,
    text: Text,
    view: Box<View<'static>>,
    viewport: Viewport,
    offscreen: Option<Offscreen>,
    /// What waits to show its words, and for how long already.
    tip: Option<(Id, Duration)>,
    /// Whether another thread has news.
    woken: Arc<AtomicBool>,
    /// Which keys are down for everything that follows.
    held: Held,
    /// When the app wants to run again, counted from now.
    wake: Option<Duration>,
}

const FIRST_VIEWPORT: Viewport = Viewport {
    size: Size::new(720.0, 480.0),
    scale: 1.0,
    covered: Insets::all(0.0),
};
/// Time between the frames of a test. No real time passes.
const STEP: Duration = Duration::from_millis(16);
/// Movement that lasts longer than this many frames never ends.
const MOST_STEPS: usize = 1000;

impl Tester {
    /// Runs a view with the dark theme, in a window of 720 by 480.
    pub fn new(mut view: impl FnMut(&mut Ui) + 'static) -> Self {
        let mut tester = Self {
            engine: Engine::new(Theme::dark()),
            window: WindowKey::MAIN,
            text: Text::new(),
            view: Box::new(move |builder| view(&mut Ui { builder })),
            viewport: FIRST_VIEWPORT,
            offscreen: None,
            tip: None,
            woken: Arc::default(),
            held: Held::default(),
            wake: None,
        };
        let woken = tester.woken.clone();
        let wake = move || woken.store(true, Ordering::Relaxed);
        tester.engine.set_waker(Waker::new(wake));
        tester.settle();
        tester
    }

    /// Changes the theme.
    pub fn theme(mut self, theme: Theme) -> Self {
        self.engine.set_theme(theme);
        self.settle();
        self
    }

    /**
        Adds a font file to the ones that text can use, like [`App::add_font`](crate::App::add_font).

        # Panics

        If the file isn't a font.
    */
    pub fn add_font(mut self, file: impl Into<Vec<u8>>) -> Self {
        if let Err(error) = self.text.add_font(file.into()) {
            panic!("this font can't be used: {error}");
        }
        self.engine.fonts_changed();
        self.settle();
        self
    }

    /// Changes the window size in logical pixels, and how many physical pixels one of them has.
    pub fn window(mut self, width: f32, height: f32, scale: f32) -> Self {
        self.viewport = Viewport {
            size: Size::new(width, height),
            scale,
            covered: Insets::all(0.0),
        };
        self.settle();
        self
    }

    /// Acts as if the user had turned movement off in their system.
    pub fn calm(mut self) -> Self {
        self.engine.everywhere(&mut |window| {
            window.set_calm(true);
            false
        });
        self.settle();
        self
    }

    /// Lets time pass, frame by frame, for apps and shaders that keep moving, and for those that
    /// asked for it with [`Ui::wake_after`].
    pub fn wait(&mut self, time: Duration) {
        let frames = time.as_micros().div_ceil(STEP.as_micros());
        for _ in 0..frames {
            self.frame();
        }
    }

    /**
        Lets one more frame pass, and says whether something still moves. A window where nothing
        moves uses no power, so this finds animations that never end.
    */
    pub fn is_moving(&mut self) -> bool {
        self.frame()
    }

    /// The titles of the windows that [`Ui::window`] opened, in the order your code describes them.
    pub fn windows(&self) -> Vec<String> {
        let windows = self.engine.windows().into_iter();
        windows
            .map(|(_, settings)| settings.title.clone())
            .collect()
    }

    /**
        Goes on with another window. Clicks, keys, labels and pictures mean that one from here on,
        until it closes or [`Tester::switch_to_main`].
    */
    pub fn switch_to(&mut self, title: &str) -> Result<(), TestError> {
        let windows = self.engine.windows();
        let found = windows.iter().find(|(_, settings)| settings.title == title);
        let (key, _) = found.ok_or_else(|| TestError::NotFound(title.to_owned()))?;
        self.window = *key;
        Ok(())
    }

    /// Goes back to the window that the app starts with.
    pub fn switch_to_main(&mut self) {
        self.window = WindowKey::MAIN;
    }

    /// Acts as if the user had closed the window, with the button in its title bar for example.
    pub fn close(&mut self) {
        self.send(&[Event::CloseAsked]);
    }

    /// Whether anything on screen has this label.
    pub fn has(&self, label: &str) -> bool {
        self.find(label).is_ok()
    }

    /// Where the first thing with this label is, in logical pixels.
    pub fn area(&self, label: &str) -> Result<Area, TestError> {
        let scale = self.viewport.scale * self.current().zoom();
        let area = self.find(label)?.area;
        Ok(Area::new(
            area.x / scale,
            area.y / scale,
            area.width / scale,
            area.height / scale,
        ))
    }

    /// Everything on screen as a screen reader sees it.
    pub fn elements(&self) -> Vec<SemanticNode> {
        self.current().semantics()
    }

    /// Clicks the middle of the first thing with this label.
    pub fn click(&mut self, label: &str) -> Result<(), TestError> {
        self.hover(label)?;
        self.send(&[Event::Down(Pointer::Mouse), Event::Up(Pointer::Mouse)]);
        Ok(())
    }

    /// Moves the mouse over the first thing with this label.
    pub fn hover(&mut self, label: &str) -> Result<(), TestError> {
        let center = self.area(label)?.center();
        self.send(&[Event::Moved(Pointer::Mouse, center)]);
        Ok(())
    }

    /// Presses the right mouse button on something, which opens its menu.
    pub fn right_click(&mut self, label: &str) -> Result<(), TestError> {
        self.hover(label)?;
        self.send(&[Event::MenuAsked { by_mouse: true }]);
        Ok(())
    }

    /// Holds the mouse down on the first thing with this label, until [`Tester::release`].
    pub fn press(&mut self, label: &str) -> Result<(), TestError> {
        self.hover(label)?;
        self.send(&[Event::Down(Pointer::Mouse)]);
        Ok(())
    }

    /// Lets go of the mouse.
    pub fn release(&mut self) {
        self.send(&[Event::Up(Pointer::Mouse)]);
    }

    /// Drags the first thing with this label, in logical pixels.
    pub fn drag(&mut self, label: &str, x: f32, y: f32) -> Result<(), TestError> {
        self.press(label)?;
        let start = self.area(label)?.center();
        self.send(&[Event::Moved(
            Pointer::Mouse,
            Point::new(start.x + x, start.y + y),
        )]);
        self.release();
        Ok(())
    }

    /// Holds keys such as Shift down until the next call. [`Modifiers::NONE`] lets go of them.
    pub fn hold(&mut self, modifiers: Modifiers) {
        self.held = Held {
            shift: modifiers.shift,
            word: modifiers.command,
        };
        self.send(&[Event::Held(self.held), Event::Modifiers(modifiers)]);
    }

    /// Drags something with the middle mouse button, in logical pixels.
    pub fn middle_drag(&mut self, label: &str, x: f32, y: f32) -> Result<(), TestError> {
        let start = self.area(label)?.center();
        self.hover(label)?;
        self.send(&[
            Event::MiddleDown,
            Event::Moved(Pointer::Mouse, Point::new(start.x + x, start.y + y)),
            Event::MiddleUp,
        ]);
        Ok(())
    }

    /// Turns the wheel over the first thing with this label. Down and right are positive.
    pub fn scroll(&mut self, label: &str, x: f32, y: f32) -> Result<(), TestError> {
        self.hover(label)?;
        self.send(&[Event::Scrolled {
            distance: Point::new(x, y),
            smooth: false,
        }]);
        Ok(())
    }

    /// Presses and lets go of a key, together with the keys that are on [`hold`](Self::hold).
    pub fn key(&mut self, key: Key) {
        let held = self.held;
        self.send(&[true, false].map(|down| Event::Key { key, down, held }));
    }

    /**
        Presses a key combination, such as `"Ctrl+S"`. Like in a window, `"Ctrl+A"` and `"Ctrl+Z"`
        reach a text field if the app doesn't use them. Words that name no keys do nothing.
    */
    pub fn shortcut(&mut self, keys: &str) {
        let Ok(keys) = keys.parse::<Keys>() else {
            return;
        };
        let is_used = self.current_mut().handle(Event::Keys(keys.clone()));
        self.settle();
        let letter = keys.key.chars().next().filter(|_| keys.key.len() == 1);
        if let Some(letter) = letter
            && keys.command
            && !keys.alt
            && !is_used
            && let Some(shortcut) = Shortcut::for_letter(letter, keys.shift)
        {
            self.send(&[Event::Shortcut(shortcut)]);
        }
    }

    /// What the app has asked the window to do since the last call.
    pub fn asks(&mut self) -> Asks {
        self.current_mut().take_asks()
    }

    /// Types text into the text field that has the keyboard.
    pub fn type_text(&mut self, text: &str) {
        let letters = text
            .chars()
            .map(|letter| Event::Typed(letter.to_string().into()));
        self.send(&letters.collect::<Vec<_>>());
    }

    /// The text in the first text field with this label. A password is only dots.
    pub fn text(&self, label: &str) -> Result<String, TestError> {
        let text = self.find(label)?.text;
        text.map(|text| text.to_string())
            .ok_or_else(|| TestError::NotFound(label.to_owned()))
    }

    /// Copies what is selected, as Ctrl+C does.
    pub fn copy(&mut self) -> Option<String> {
        self.send(&[Event::Shortcut(Shortcut::Copy)]);
        self.current_mut().take_copied()
    }

    /// Hands events straight to the window, as for several fingers at once.
    pub fn send(&mut self, events: &[Event]) {
        for event in events {
            self.current_mut().handle(event.clone());
            self.settle();
        }
    }

    /// Draws the window.
    pub fn screenshot(&mut self) -> Result<Screenshot, TestError> {
        let (window, viewport) = (self.current_key(), self.viewport_of(self.current_key()));
        let Self {
            engine,
            text,
            view,
            offscreen,
            ..
        } = self;
        let offscreen = match offscreen {
            Some(offscreen) => offscreen,
            None => offscreen.insert(Offscreen::new().map_err(TestError::Render)?),
        };
        let frame = engine.frame_in(window, &mut **view, text, viewport, STEP);
        // This frame may have closed the window, and then there is nothing to see.
        let frame = frame.ok_or_else(|| TestError::NotFound("the window".to_owned()))?;
        let physical = |length: f32| (length * viewport.scale).round() as u32;
        let (width, height) = (
            physical(viewport.size.width),
            physical(viewport.size.height),
        );
        let scene = Scene {
            primitives: frame.primitives,
            background: frame.background,
            scale: frame.scale,
        };
        let pixels = offscreen
            .draw(scene, text, width, height)
            .map_err(TestError::Render)?;
        Ok(Screenshot {
            width,
            height,
            pixels,
        })
    }

    /// Makes frames until nothing moves any more.
    fn settle(&mut self) {
        for _ in 0..MOST_STEPS {
            if !self.frame() {
                return;
            }
        }
    }

    /// Makes one frame of every window, and says whether something is still on its way.
    fn frame(&mut self) -> bool {
        if self.woken.swap(false, Ordering::Relaxed) {
            self.engine.refresh();
        }
        self.wake = self.wake.map(|left| left.saturating_sub(STEP));
        if self.wake.take_if(|left| left.is_zero()).is_some() {
            self.engine.refresh();
        }
        let others = self.engine.windows().into_iter().map(|(key, _)| key);
        let keys: Vec<WindowKey> = std::iter::once(WindowKey::MAIN).chain(others).collect();
        let mut is_moving = false;
        for key in keys {
            is_moving |= self.frame_of(key);
        }
        if let Some(wake) = self.engine.take_wake() {
            self.wake = wake;
        }
        is_moving || self.engine.is_stale()
    }

    fn frame_of(&mut self, key: WindowKey) -> bool {
        let viewport = self.viewport_of(key);
        let frame = self
            .engine
            .frame_in(key, &mut *self.view, &mut self.text, viewport, STEP);
        // A window that is gone by now doesn't move.
        let Some(frame) = frame else { return false };
        let (moving, waits) = (frame.moving, frame.tip);
        if key != self.current_key() {
            return moving;
        }
        self.tip = waits.map(|id| match self.tip {
            Some((before, waited)) if before == id => (id, waited + STEP),
            _ => (id, Duration::ZERO),
        });
        if let Some((id, waited)) = self.tip
            && waited >= TIP_DELAY
        {
            self.current_mut().show_tip(id);
        }
        moving
    }

    /// The window that the test works with. If it closed, that is the first one again.
    fn current_key(&self) -> WindowKey {
        if self.engine.at(self.window).is_some() {
            self.window
        } else {
            WindowKey::MAIN
        }
    }

    fn current(&self) -> &Engine {
        self.engine.at(self.window).unwrap_or(&self.engine)
    }

    fn current_mut(&mut self) -> &mut Engine {
        let key = self.current_key();
        self.engine
            .at_mut(key)
            .expect("the current window is always an open one")
    }

    /// How large a window is. All of them are on the same screen.
    fn viewport_of(&self, key: WindowKey) -> Viewport {
        let windows = self.engine.windows();
        let settings = windows.iter().find(|(other, _)| *other == key);
        settings.map_or(self.viewport, |(_, settings)| Viewport {
            size: settings.size,
            ..self.viewport
        })
    }

    /// The first element with these words. One that can be used comes before the text beside it.
    fn find(&self, label: &str) -> Result<SemanticNode, TestError> {
        let elements = self.current().semantics().into_iter();
        let named: Vec<SemanticNode> = elements
            .filter(|element| &*element.label == label)
            .collect();
        let used = named.iter().position(|element| element.interactive);
        named
            .into_iter()
            .nth(used.unwrap_or(0))
            .ok_or_else(|| TestError::NotFound(label.to_owned()))
    }
}
