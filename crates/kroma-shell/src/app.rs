//! The running window: events come in, frames go out, and nothing happens in between.

use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use kroma_core::cursor::Cursor;
use kroma_core::engine::{Asks, Engine, TIP_DELAY, View};
use kroma_core::geometry::{Area, Point, Size};
use kroma_core::id::Id;
use kroma_core::image::Image;
use kroma_core::input::{Event, Pointer};
use kroma_core::theme::Theme;
use kroma_core::wake::Waker;
use kroma_render::{RenderError, Scene, Shown, WindowRenderer};
use kroma_text::Text;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy};
use winit::keyboard::ModifiersState;
use winit::window::{
    CursorIcon, Fullscreen, Icon, ResizeDirection, Theme as SystemTheme, Window, WindowId,
};

use crate::clicks::Clicks;
use crate::clipboard::Clipboard;
use crate::keyboard::{self, Asked};
use crate::reader::{Message, Request, ScreenReader};
use crate::report::Report;
use crate::space::Space;
use crate::{Options, ShellError, WindowHandle, address, calm, edges, events};

/// The first frame after a rest moves this far, since nothing was measured before it.
const FIRST_STEP: Duration = Duration::from_millis(8);
/// A driver that keeps failing gets this many new starts in a row before Kroma gives up.
const MOST_RESTARTS: u32 = 20;
/// Windows needs a moment to start a crashed driver again.
const RESTART_AFTER: Duration = Duration::from_millis(500);

/// What exists while the window is open.
struct Open {
    window: Arc<Window>,
    /// Nothing while the graphics driver is gone.
    renderer: Option<WindowRenderer>,
    reader: ScreenReader,
    clipboard: Clipboard,
    /// What the window was told last, so it only hears about changes.
    cursor: Cursor,
    /// The edge under the mouse, if the window has no frame of the system to take instead.
    edge: Option<ResizeDirection>,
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

    /// Notes whether the mouse is at an edge that resizes the window, and shows it.
    fn find_edge(&mut self, mouse: PhysicalPosition<f64>) {
        let can_resize = !self.window.is_maximized() && self.window.fullscreen().is_none();
        let scale = self.window.scale_factor();
        let at: LogicalPosition<f32> = mouse.to_logical(scale);
        let size: LogicalSize<f32> = self.window.inner_size().to_logical(scale);
        let edge = edges::direction_at(Point::new(at.x, at.y), Size::new(size.width, size.height))
            .filter(|_| can_resize);
        if self.edge == edge {
            return;
        }
        self.edge = edge;
        match edge {
            Some(edge) => {
                self.window.set_cursor_visible(true);
                self.window.set_cursor(CursorIcon::from(edge));
                // Whatever is under the mouse afterwards has to be shown anew.
                self.cursor = Cursor::Hidden;
            }
            None => self.window.set_cursor(CursorIcon::Default),
        }
    }

    /// Lets the user take a window without a frame by its edges. Returns whether they just did.
    fn is_resized_by(&mut self, event: &WindowEvent) -> bool {
        match event {
            WindowEvent::CursorMoved { position, .. } => self.find_edge(*position),
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                let taken = self.edge.take();
                return taken.is_some_and(|edge| self.window.drag_resize_window(edge).is_ok());
            }
            _ => {}
        }
        false
    }

    /// What the clipboard holds for the text field with the keyboard, or for the app.
    fn pasted(&mut self, engine: &Engine, read_image: fn(&[u8]) -> Option<Image>) -> Vec<Event> {
        let edits = engine.is_editing();
        let wants_text = edits || engine.wants_pasted_text();
        let text = if wants_text {
            self.clipboard.read().filter(|text| !text.is_empty())
        } else {
            None
        };
        // A copied table comes as text and as a picture of it. A text field takes the text.
        let wants_image = engine.wants_pasted_image() && !(edits && text.is_some());
        let image = if wants_image {
            self.clipboard.read_image(read_image)
        } else {
            None
        };
        let text = text.map(|text| Event::Pasted(text.into()));
        let image = image.map(Event::PastedImage);
        text.into_iter().chain(image).collect()
    }

    /// Tells the window what the mouse looks like, and where letters are typed if anywhere.
    fn follow(&mut self, engine: &Engine) {
        let cursor = engine.cursor();
        if self.cursor != cursor && self.edge.is_none() {
            self.cursor = cursor;
            self.window.set_cursor_visible(cursor != Cursor::Hidden);
            self.window.set_cursor(match cursor {
                Cursor::Text => CursorIcon::Text,
                Cursor::Hand => CursorIcon::Pointer,
                Cursor::Grab => CursorIcon::Grab,
                Cursor::Grabbing => CursorIcon::Grabbing,
                Cursor::ResizeAcross => CursorIcon::EwResize,
                Cursor::ResizeDown => CursorIcon::NsResize,
                Cursor::Cross => CursorIcon::Crosshair,
                Cursor::Forbidden => CursorIcon::NotAllowed,
                // The arrow, and a hidden one, whose shape doesn't matter.
                _ => CursorIcon::Default,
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
    /// What waits to show a few words, and when it does.
    tip_at: Option<(Id, Instant)>,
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
        let mut engine = Engine::new(theme);
        let own = proxy.clone();
        // Sending only fails once the window is gone, and then there is nothing to wake.
        engine.set_waker(Waker::new(move || drop(own.send_event(Message::Wake))));
        Self {
            options,
            text,
            view,
            proxy,
            engine,
            open: None,
            modifiers: ModifiersState::empty(),
            clicks: Clicks::default(),
            last_frame: None,
            refresh_at: None,
            blink_at: None,
            tip_at: None,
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
            .with_maximized(self.options.maximized)
            .with_decorations(self.options.decorations)
            .with_visible(false);
        // An app on a phone always has the whole screen. iOS would cut it to this size.
        if !cfg!(any(target_os = "ios", target_os = "android")) {
            attributes = attributes.with_inner_size(LogicalSize::new(width, height));
        }
        if let Some(Size { width, height }) = self.options.smallest {
            attributes = attributes.with_min_inner_size(LogicalSize::new(width, height));
        }
        let icon = self.options.icon.as_ref().and_then(icon);
        let attributes = attributes.with_window_icon(icon);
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
        self.engine.set_maximized(window.is_maximized());
        self.engine
            .set_window_handle(Some(Rc::new(WindowHandle(window.clone()))));
        let clipboard = Clipboard::new(events, &window);
        self.open = Some(Open {
            window,
            renderer: Some(renderer),
            reader,
            clipboard,
            cursor: Cursor::default(),
            edge: None,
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
        let shown = match &mut open.renderer {
            Some(renderer) => {
                if self.report.is_time_for_trouble() {
                    renderer.lose();
                }
                renderer.resize(pixels.width, pixels.height);
                renderer.draw(scene, &mut self.text, || open.window.pre_present_notify())
            }
            None => Shown::Lost,
        };
        self.report.say(|| {
            let (width, height) = (pixels.width, pixels.height);
            format!("a frame of {width} by {height} pixels, shown: {shown:?}")
        });

        let moving = frame.moving || frame.running;
        self.refresh_at = frame.wake_after.map(|delay| now + delay);
        self.blink_at = frame.blink_after.map(|delay| now + delay);
        self.last_frame = moving.then_some(now);
        self.tip_at = frame.tip.map(|id| match self.tip_at {
            Some((before, when)) if before == id => (id, when),
            _ => (id, now + TIP_DELAY),
        });
        let tip_at = self.tip_at.map(|(_, when)| when);
        let next = [self.refresh_at, self.blink_at, tip_at]
            .into_iter()
            .flatten()
            .min();
        events.set_control_flow(next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
        if let Some(copied) = self.engine.take_copied() {
            open.clipboard.write(copied);
        }
        open.follow(&self.engine);
        if shown == Shown::TryAgain || (moving && shown == Shown::Yes && !open.is_hidden()) {
            open.window.request_redraw();
        }
        self.obey(events);
        match shown {
            Shown::Lost => self.restart_renderer(events),
            Shown::Yes => {
                self.restarts = 0;
                self.tell_screen_reader();
            }
            Shown::TryAgain | Shown::Hidden => {}
        }
    }

    /// Does what the app asked for while it described the window.
    fn obey(&mut self, events: &ActiveEventLoop) {
        let Asks {
            title,
            full_screen,
            address,
            close,
            minimize,
            maximized,
            drag,
            ..
        } = self.engine.take_asks();
        let Some(open) = &self.open else { return };
        if let Some(title) = title.filter(|title| *title != self.options.title) {
            open.window.set_title(&title);
            self.options.title = title;
        }
        if let Some(full) = full_screen {
            let whole = full.then_some(Fullscreen::Borderless(None));
            open.window.set_fullscreen(whole);
        }
        if let Some(maximized) = maximized {
            open.window.set_maximized(maximized);
        }
        if minimize {
            open.window.set_minimized(true);
        }
        let is_dragged = drag && open.window.drag_window().is_ok();
        if let Some(address) = address
            && let Err(error) = address::open(&address)
        {
            eprintln!("kroma: {address:?} was not opened: {error}");
        }
        if close {
            events.exit();
        }
        if is_dragged {
            // The window system keeps the mouse now, and won't say when it is let go.
            self.handle(vec![Event::Left(Pointer::Mouse)]);
        }
    }

    /// Closes the window, or shows it if the app wants to say something first.
    fn ask_to_close(&mut self, events: &ActiveEventLoop) {
        self.handle(vec![Event::CloseAsked]);
        // A minimized window draws nothing, so what was asked for would wait until it is back.
        self.obey(events);
        if let Some(open) = self.open.as_ref().filter(|open| open.is_hidden())
            && !events.exiting()
        {
            open.window.set_minimized(false);
            open.window.focus_window();
        }
    }

    /// Starts over on a new driver, or on another adapter when the old one is gone.
    fn restart_renderer(&mut self, events: &ActiveEventLoop) {
        let Some(open) = &mut self.open else { return };
        self.restarts += 1;
        // Two renderers can't share a window, so the old one goes first.
        open.renderer = None;
        match connect(events, &open.window) {
            Ok(renderer) if self.restarts < MOST_RESTARTS => {
                self.report.say(|| {
                    format!(
                        "the driver was gone, now it draws with {}",
                        renderer.adapter()
                    )
                });
                open.renderer = Some(renderer);
                open.window.request_redraw();
            }
            Ok(_) => self.fail(events, ShellError::Render(RenderError::KeepsFailing)),
            Err(_) if self.restarts < MOST_RESTARTS => {
                let next = Instant::now() + RESTART_AFTER;
                self.refresh_at = Some(next);
                events.set_control_flow(ControlFlow::WaitUntil(next));
            }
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

fn icon(image: &Image) -> Option<Icon> {
    let icon = Icon::from_rgba(image.pixels().to_vec(), image.width(), image.height());
    icon.map_err(|error| eprintln!("kroma: the window's icon can't be used: {error}"))
        .ok()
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
        self.engine.set_window_handle(None);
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
        if let Some((id, _)) = self.tip_at.filter(|(_, when)| *when <= now) {
            self.engine.show_tip(id);
        }
        self.redraw();
    }

    fn user_event(&mut self, _: &ActiveEventLoop, message: Message) {
        let message = match message {
            Message::Reader(message) => message,
            Message::Wake => {
                self.engine.refresh();
                self.redraw();
                return;
            }
        };
        let Some(request) = ScreenReader::read(&message, &self.engine) else {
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
        if !self.options.decorations && open.is_resized_by(&event) {
            self.handle(vec![Event::Left(Pointer::Mouse)]);
            return;
        }
        match event {
            WindowEvent::RedrawRequested => self.draw(events),
            WindowEvent::CloseRequested => self.ask_to_close(events),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                let full = open.window.fullscreen().is_some();
                self.engine.set_full_screen(full);
                self.engine.set_maximized(open.window.is_maximized());
                self.redraw();
            }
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
                self.handle(vec![
                    Event::Held(keyboard::held(self.modifiers)),
                    Event::Modifiers(keyboard::modifiers(self.modifiers)),
                ]);
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if keyboard::asks_for_menu(&event, self.modifiers) {
                    self.handle(vec![Event::MenuAsked { by_mouse: false }]);
                    return;
                }
                // A shortcut of the app comes before what the key means to the controls.
                if let Some(keys) = keyboard::keys(&event, self.modifiers)
                    && self.engine.handle(Event::Keys(keys))
                {
                    self.redraw();
                    return;
                }
                let asked = match keyboard::translate(
                    &event,
                    self.modifiers,
                    self.engine.repeats_enter(),
                ) {
                    Asked::Events(events) => events,
                    Asked::Paste => open.pasted(&self.engine, self.options.read_image),
                };
                self.handle(asked);
            }
            event => {
                self.handle(events::translate(&event, scale, self.modifiers.shift_key()));
                // The window only follows the mouse if it is told at once.
                self.obey(events);
            }
        }
    }
}
