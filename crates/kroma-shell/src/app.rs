//! The running window: events come in, frames go out, and nothing happens in between.

use std::sync::Arc;
use std::time::{Duration, Instant};

use kroma_core::engine::{Cursor, Engine, View};
use kroma_core::geometry::{Area, Size};
use kroma_core::input::Event;
use kroma_core::theme::Theme;
use kroma_render::{Scene, Shown, WindowRenderer};
use kroma_text::Text;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy};
use winit::keyboard::ModifiersState;
use winit::window::{CursorIcon, Theme as SystemTheme, Window, WindowId};

use crate::clicks::Clicks;
use crate::clipboard::Clipboard;
use crate::keyboard::{self, Asked};
use crate::reader::{Message, Request, ScreenReader};
use crate::report::Report;
use crate::space::Space;
use crate::{Options, ShellError, calm, events};

/// The first frame after a rest moves this far, since nothing was measured before it.
const FIRST_STEP: Duration = Duration::from_millis(8);
/// A driver that keeps failing gets this many new starts in a row before Kroma gives up.
const MOST_RESTARTS: u32 = 3;

/// What exists while the window is open.
struct Open {
    window: Arc<Window>,
    renderer: WindowRenderer,
    reader: ScreenReader,
    clipboard: Clipboard,
    /// What the window was told last, so it only hears about changes.
    cursor: Cursor,
    caret: Option<Area>,
    takes_text: bool,
    /// Whether other windows lie over all of it, as far as the system says so.
    covered: bool,
}

impl Open {
    /// Whether nobody can see the window, so what moves in it can rest.
    fn is_hidden(&self) -> bool {
        self.covered || self.window.is_minimized() == Some(true)
    }

    /// Tells the window what the mouse looks like, and where letters are typed if anywhere.
    fn follow(&mut self, engine: &Engine) {
        let cursor = engine.cursor();
        if self.cursor != cursor {
            self.cursor = cursor;
            self.window.set_cursor(match cursor {
                Cursor::Arrow => CursorIcon::Default,
                Cursor::Text => CursorIcon::Text,
            });
        }
        // On a phone, this also opens and closes the keyboard.
        let takes_text = engine.is_editing();
        if self.takes_text != takes_text {
            self.takes_text = takes_text;
            self.window.set_ime_allowed(takes_text);
        }
        let caret = engine.caret();
        if self.caret != caret {
            self.caret = caret;
            if let Some(caret) = caret {
                self.window.set_ime_cursor_area(
                    LogicalPosition::new(caret.x, caret.y),
                    LogicalSize::new(caret.width, caret.height),
                );
            }
        }
    }
}

pub(crate) struct App {
    options: Options,
    text: Text,
    view: Box<View<'static>>,
    proxy: EventLoopProxy<Message>,
    engine: Engine,
    open: Option<Open>,
    modifiers: ModifiersState,
    clicks: Clicks,
    last_frame: Option<Instant>,
    /// When the app's code wants to run again.
    refresh_at: Option<Instant>,
    /// When the caret has to blink next.
    blink_at: Option<Instant>,
    restarts: u32,
    report: Report,
    outcome: Result<(), ShellError>,
}

impl App {
    pub fn new(
        options: Options,
        text: Text,
        view: Box<View<'static>>,
        proxy: EventLoopProxy<Message>,
    ) -> Self {
        let theme = options.theme.clone().unwrap_or_else(Theme::light);
        Self {
            options,
            text,
            view,
            proxy,
            engine: Engine::new(theme),
            open: None,
            modifiers: ModifiersState::empty(),
            clicks: Clicks::default(),
            last_frame: None,
            refresh_at: None,
            blink_at: None,
            restarts: 0,
            report: Report::new(),
            outcome: Ok(()),
        }
    }

    /// Whether the window closed because the user wanted it to.
    pub fn finish(self) -> Result<(), ShellError> {
        self.outcome
    }

    fn open_window(&mut self, events: &ActiveEventLoop) -> Result<(), ShellError> {
        let Size { width, height } = self.options.size;
        // The window stays hidden until its first frame is ready, so it never flashes white.
        let mut attributes = Window::default_attributes()
            .with_title(&self.options.title)
            .with_visible(false);
        // An app on a phone always has the whole screen. iOS would cut it to this size.
        if !cfg!(any(target_os = "ios", target_os = "android")) {
            attributes = attributes.with_inner_size(LogicalSize::new(width, height));
        }
        let window = events
            .create_window(attributes)
            .map_err(|error| ShellError::NoWindow(error.to_string()))?;
        let window = Arc::new(window);
        let reader = ScreenReader::new(events, &window, self.proxy.clone());
        let renderer = connect(events, &window)?;
        self.report
            .say(|| format!("the window opened and draws with {}", renderer.adapter()));
        self.follow_system_theme(window.theme());
        self.engine.set_calm(calm::is_wanted(events));
        let clipboard = Clipboard::new(events, &window);
        self.open = Some(Open {
            window,
            renderer,
            reader,
            clipboard,
            cursor: Cursor::default(),
            caret: None,
            takes_text: false,
            covered: false,
        });
        self.draw(events);
        if let Some(open) = &self.open {
            open.window.set_visible(true);
            // Some systems throw away what was drawn while hidden.
            open.window.request_redraw();
        }
        Ok(())
    }

    fn follow_system_theme(&mut self, system: Option<SystemTheme>) {
        if self.options.theme.is_none() {
            self.engine.set_theme(match system {
                Some(SystemTheme::Dark) => Theme::dark(),
                Some(SystemTheme::Light) | None => Theme::light(),
            });
        }
    }

    fn draw(&mut self, events: &ActiveEventLoop) {
        let Some(open) = &mut self.open else { return };
        let Some(Space { pixels, viewport }) = Space::of(&open.window) else {
            return;
        };
        let now = Instant::now();
        let elapsed = self.last_frame.map_or(FIRST_STEP, |last| now - last);
        let frame = self
            .engine
            .frame(&mut *self.view, &mut self.text, viewport, elapsed);
        let scene = Scene {
            primitives: frame.primitives,
            background: frame.background,
            scale: viewport.scale,
        };
        open.renderer.resize(pixels.width, pixels.height);
        let shown = open
            .renderer
            .draw(scene, &mut self.text, || open.window.pre_present_notify());
        self.report.say(|| {
            let (width, height) = (pixels.width, pixels.height);
            format!("a frame of {width} by {height} pixels, shown: {shown:?}")
        });

        let moving = frame.moving || frame.running;
        self.refresh_at = frame.wake_after.map(|delay| now + delay);
        self.blink_at = frame.blink_after.map(|delay| now + delay);
        self.last_frame = moving.then_some(now);
        let next = self.refresh_at.into_iter().chain(self.blink_at).min();
        events.set_control_flow(next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
        if let Some(copied) = self.engine.take_copied() {
            open.clipboard.write(copied);
        }
        open.follow(&self.engine);
        if shown == Shown::TryAgain || (moving && shown == Shown::Yes && !open.is_hidden()) {
            open.window.request_redraw();
        }
        match shown {
            Shown::Lost => self.restart_renderer(events),
            Shown::Yes => {
                self.restarts = 0;
                self.tell_screen_reader();
            }
            Shown::TryAgain | Shown::Hidden => {}
        }
    }

    /// Starts over on a new driver, or on another adapter when the old one is gone.
    fn restart_renderer(&mut self, events: &ActiveEventLoop) {
        let Some(open) = &mut self.open else { return };
        self.restarts += 1;
        match connect(events, &open.window) {
            Ok(renderer) => {
                open.renderer = renderer;
                open.window.request_redraw();
            }
            Err(_) if self.restarts < MOST_RESTARTS => open.window.request_redraw(),
            Err(error) => self.fail(events, error),
        }
    }

    fn tell_screen_reader(&mut self) {
        if let Some(open) = &mut self.open {
            open.reader.update(&self.engine, &self.options.title);
        }
    }

    fn fail(&mut self, events: &ActiveEventLoop, error: ShellError) {
        // The window library never returns on iOS, so the app would stay open with a black screen.
        if cfg!(target_os = "ios") {
            eprintln!("kroma: {error}");
            std::process::exit(1);
        }
        self.outcome = Err(error);
        events.exit();
    }

    /// Passes events on, and draws again if they changed anything.
    fn handle(&mut self, events: Vec<Event>) {
        let mut changed = false;
        for event in events {
            let event = self.clicks.count(event, Instant::now());
            changed |= self.engine.handle(event);
        }
        if let Some(open) = &mut self.open {
            open.follow(&self.engine);
        }
        if changed {
            self.redraw();
        }
    }

    fn redraw(&self) {
        if let Some(open) = &self.open {
            open.window.request_redraw();
        }
    }
}

fn connect(events: &ActiveEventLoop, window: &Arc<Window>) -> Result<WindowRenderer, ShellError> {
    let pixels = window.inner_size();
    let display = Box::new(events.owned_display_handle());
    Ok(WindowRenderer::new(
        window.clone(),
        Some(display),
        pixels.width,
        pixels.height,
    )?)
}

impl ApplicationHandler<Message> for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.open.is_none()
            && let Err(error) = self.open_window(events)
        {
            self.fail(events, error);
        }
    }

    /// Phones take the screen away from an app in the background.
    fn suspended(&mut self, _: &ActiveEventLoop) {
        self.open = None;
        self.last_frame = None;
    }

    #[cfg(target_os = "android")]
    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        use winit::platform::android::ActiveEventLoopExtAndroid;
        if self.open.is_none() && crate::android::screen_is_gone(events.android_app()) {
            events.exit();
        }
    }

    fn new_events(&mut self, _: &ActiveEventLoop, cause: StartCause) {
        let StartCause::ResumeTimeReached { .. } = cause else {
            return;
        };
        let now = Instant::now();
        if self.refresh_at.take_if(|when| *when <= now).is_some() {
            self.engine.refresh();
        }
        if self.blink_at.take_if(|when| *when <= now).is_some() {
            self.engine.blink();
        }
        self.redraw();
    }

    fn user_event(&mut self, _: &ActiveEventLoop, message: Message) {
        let Some(request) = ScreenReader::read(&message) else {
            return;
        };
        let changed = match request {
            Request::Describe => {
                self.tell_screen_reader();
                false
            }
            Request::Act(event) => self.engine.handle(event),
        };
        if changed {
            self.redraw();
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(open) = &mut self.open else { return };
        open.reader.window_changed(&open.window, &event);
        let scale = open.window.scale_factor();
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::RedrawRequested => self.draw(events),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => self.redraw(),
            WindowEvent::ThemeChanged(theme) => {
                self.follow_system_theme(Some(theme));
                self.redraw();
            }
            #[cfg(target_os = "android")]
            event if events::is_back(&event) => {
                use winit::platform::android::ActiveEventLoopExtAndroid;
                crate::android::step_back(events.android_app());
            }
            // The user may have been in the system's settings, or have looked at another window.
            WindowEvent::Focused(true) => {
                self.engine.set_calm(calm::is_wanted(events));
                self.handle(vec![Event::Returned]);
                self.redraw();
            }
            WindowEvent::Occluded(covered) => {
                open.covered = covered;
                if !covered {
                    self.redraw();
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers.state();
                self.handle(vec![Event::Held(keyboard::held(self.modifiers))]);
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let asked = match keyboard::translate(&event, self.modifiers) {
                    Asked::Events(events) => events,
                    Asked::Paste if !self.engine.is_editing() => Vec::new(),
                    Asked::Paste => {
                        let pasted = open.clipboard.read();
                        pasted
                            .map(|text| Event::Pasted(text.into()))
                            .into_iter()
                            .collect()
                    }
                };
                self.handle(asked);
            }
            event => self.handle(events::translate(&event, scale, self.modifiers.shift_key())),
        }
    }
}
