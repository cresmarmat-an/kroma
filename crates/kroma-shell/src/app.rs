//! The running app: events come in, frames go out, and nothing happens in between.

use std::time::{Duration, Instant};

use kroma_core::engine::{Asks, Engine, TIP_DELAY, View, WindowKey};
use kroma_core::geometry::Size;
use kroma_core::image::Image;
use kroma_core::input::{Event, Pointer};
use kroma_core::theme::Theme;
use kroma_core::wake::Waker;
use kroma_core::window::{Screen, WindowSettings};
use kroma_render::{RenderError, Scene, Shown, WindowRenderer};
use kroma_text::Text;
use winit::application::ApplicationHandler;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy};
use winit::window::{Fullscreen, Theme as SystemTheme, WindowId};

use crate::clipboard::Clipboard;
use crate::grip::Grip;
use crate::keyboard::{self, Asked};
use crate::native::Mouse;
use crate::pane::Pane;
use crate::reader::{Message, Request, ScreenReader};
use crate::report::Report;
use crate::space::Space;
use crate::{Options, ShellError, address, calm, events, placing};

/// The first frame after a rest moves this far, since nothing was measured before it.
const FIRST_STEP: Duration = Duration::from_millis(8);
/// A driver that keeps failing gets this many new starts in a row before Kroma gives up.
const MOST_RESTARTS: u32 = 20;
/// Windows needs a moment to start a crashed driver again.
const RESTART_AFTER: Duration = Duration::from_millis(500);
/// How often to look for new screens while the app wants to know them. No event tells.
const LOOK_FOR_SCREENS: Duration = Duration::from_secs(2);
/// A window can open another one at once, and so on, but not for ever.
const MOST_ROUNDS: usize = 8;

pub(crate) struct App {
    options: Options,
    text: Text,
    view: Box<View<'static>>,
    proxy: EventLoopProxy<Message>,
    engine: Engine,
    /// The windows that are open. The one that the app starts with comes first.
    panes: Vec<Pane>,
    /// The system's clipboard, for all of them.
    clipboard: Option<Clipboard>,
    /// Where the mouse is, as long as a window needs to know that all the time.
    mouse: Option<Mouse>,
    /// Windows that the system refused to open. Asking again and again wouldn't help.
    refused: Vec<WindowKey>,
    /// When the app's code wants to run again.
    refresh_at: Option<Instant>,
    /// When to look for new screens.
    screens_at: Option<Instant>,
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
        if cfg!(any(target_os = "ios", target_os = "android")) {
            engine.allow_one_window();
        }
        Self {
            options,
            text,
            view,
            proxy,
            engine,
            panes: Vec::new(),
            clipboard: None,
            mouse: None,
            refused: Vec::new(),
            refresh_at: None,
            screens_at: None,
            report: Report::new(),
            outcome: Ok(()),
        }
    }

    /// Whether the app ended because the user wanted it to.
    pub fn finish(self) -> Result<(), ShellError> {
        self.outcome
    }

    fn pane(&mut self, key: WindowKey) -> Option<&mut Pane> {
        self.panes.iter_mut().find(|pane| pane.key == key)
    }

    /// Opens a window, draws it for the first time and shows it.
    fn open_pane(
        &mut self,
        key: WindowKey,
        settings: WindowSettings,
        events: &ActiveEventLoop,
    ) -> Result<(), ShellError> {
        let takes_focus = settings.takes_focus;
        let open = |see_through| {
            let (settings, proxy) = (settings.clone(), self.proxy.clone());
            let others = renderers(&self.panes);
            Pane::open(key, settings, events, proxy, others, see_through)
        };
        let mut pane = open(settings.transparent)?;
        if pane.has_to_be_plain() {
            drop(pane);
            pane = open(false)?;
        }
        if let Some(renderer) = &pane.renderer {
            self.report
                .say(|| format!("the window opened and draws with {}", renderer.adapter()));
        }
        if key == WindowKey::MAIN {
            self.follow_system_theme(pane.window.theme());
            self.clipboard = Some(Clipboard::new(events, &pane.window));
        }
        if let Some(engine) = self.engine.at_mut(key) {
            engine.set_calm(calm::is_wanted(events));
            engine.set_maximized(pane.window.is_maximized());
            engine.set_active(takes_focus);
            engine.set_window_handle(Some(pane.handle()));
            engine.set_shows_behind(pane.shows_behind());
        }
        self.panes.push(pane);
        self.find_place(key, events);
        self.draw(key, events);
        // The app's code may have closed it right away, now that it knows what the window can do.
        let is_wanted = self.engine.at(key).is_some();
        if let Some(pane) = self.pane(key).filter(|_| is_wanted) {
            pane.appear();
            // Some systems throw away what was drawn while hidden.
            pane.window.request_redraw();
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

    /// Tells the engine where a window is now.
    fn find_place(&mut self, key: WindowKey, events: &ActiveEventLoop) {
        let Some(pane) = self.panes.iter().find(|pane| pane.key == key) else {
            return;
        };
        let (screen, place) = placing::whereabouts(events, &pane.window);
        if let Some(engine) = self.engine.at_mut(key) {
            engine.set_position(screen, place);
        }
    }

    fn find_screens(&mut self, events: &ActiveEventLoop) {
        let screens = placing::screens(events).into_iter();
        let screens: Vec<Screen> = screens.map(|(_, screen)| screen).collect();
        self.engine.set_screens(&screens.into());
    }

    /// Makes a frame of one window.
    fn draw(&mut self, key: WindowKey, events: &ActiveEventLoop) {
        let Some(pane) = self.panes.iter_mut().find(|pane| pane.key == key) else {
            return;
        };
        let Some(Space { pixels, viewport }) = Space::of(&pane.window) else {
            return;
        };
        let now = Instant::now();
        let elapsed = pane.last_frame.map_or(FIRST_STEP, |last| now - last);
        let frame = self
            .engine
            .frame_in(key, &mut *self.view, &mut self.text, viewport, elapsed);
        // The code that has just run may have closed this window.
        let Some(frame) = frame else { return };
        let scene = Scene {
            primitives: frame.primitives,
            background: frame.background,
            scale: frame.scale,
        };
        let shown = match &mut pane.renderer {
            Some(renderer) => {
                if self.report.is_time_for_trouble() {
                    renderer.lose();
                }
                renderer.resize(pixels.width, pixels.height);
                renderer.draw(scene, &mut self.text, || pane.window.pre_present_notify())
            }
            None => Shown::Lost,
        };
        self.report.say(|| {
            let (width, height) = (pixels.width, pixels.height);
            format!("a frame of {width} by {height} pixels, shown: {shown:?}")
        });

        let moving = frame.moving || frame.running;
        pane.blink_at = frame.blink_after.map(|delay| now + delay);
        pane.last_frame = moving.then_some(now);
        pane.tip_at = frame.tip.map(|id| match pane.tip_at {
            Some((before, when)) if before == id => (id, when),
            _ => (id, now + TIP_DELAY),
        });
        if shown == Shown::TryAgain || (moving && shown == Shown::Yes && !pane.is_hidden()) {
            pane.window.request_redraw();
        }
        if let Some(engine) = self.engine.at(key) {
            pane.follow(engine);
        }
        match shown {
            Shown::Lost => self.restart_renderer(key, events),
            Shown::Yes => {
                pane.restarts = 0;
                self.tell_screen_reader(key);
            }
            Shown::TryAgain | Shown::Hidden => {}
        }
    }

    /// Brings all windows up to date after the app's code may have run.
    fn settle(&mut self, events: &ActiveEventLoop) {
        for _ in 0..MOST_ROUNDS {
            if !self.open_and_close(events) {
                break;
            }
        }
        for key in self.engine.take_changed(&mut self.text) {
            self.redraw(key);
        }
        self.copy_out();
        if let Some(wake) = self.engine.take_wake() {
            self.refresh_at = wake.map(|delay| Instant::now() + delay);
        }
        self.obey(events);
    }

    /// Puts what the user or the app has copied on the system's clipboard.
    fn copy_out(&mut self) {
        let mut copied = None;
        self.engine.everywhere(&mut |window| {
            copied = window.take_copied().or(copied.take());
            false
        });
        if let (Some(copied), Some(clipboard)) = (copied, &mut self.clipboard) {
            clipboard.write(copied);
        }
    }

    /// Opens and closes windows as the app's code says. Returns whether one was opened, whose
    /// first frame may have run that code again.
    fn open_and_close(&mut self, events: &ActiveEventLoop) -> bool {
        let wanted: Vec<(WindowKey, WindowSettings)> = self
            .engine
            .windows()
            .into_iter()
            .map(|(key, settings)| (key, settings.clone()))
            .collect();
        let settings_of = |key| wanted.iter().find(|(wanted, _)| *wanted == key);
        self.panes.retain(|pane| {
            pane.key == WindowKey::MAIN
                || settings_of(pane.key).is_some_and(|(_, now)| !pane.has_to_reopen_for(now))
        });
        self.refused.retain(|key| settings_of(*key).is_some());
        let mut has_opened = false;
        for (key, settings) in wanted {
            if let Some(pane) = self.pane(key) {
                pane.follow_settings(&settings, events);
            } else if !self.refused.contains(&key) {
                match self.open_pane(key, settings, events) {
                    Ok(()) => has_opened = true,
                    Err(error) => {
                        eprintln!("kroma: {error}");
                        self.refused.push(key);
                    }
                }
            }
        }
        has_opened
    }

    /// Runs the app's code with the next frame, or at once if no window needs one.
    fn renew(&mut self, events: &ActiveEventLoop) {
        self.engine.refresh();
        let shown = self.panes.iter().find(|pane| !pane.is_hidden());
        if let Some(key) = shown.map(|pane| pane.key) {
            self.redraw(key);
        } else {
            self.engine.update(&mut *self.view, &mut self.text);
            self.settle(events);
        }
    }

    /// Does what the app asked its windows for.
    fn obey(&mut self, events: &ActiveEventLoop) {
        let keys: Vec<WindowKey> = self.panes.iter().map(|pane| pane.key).collect();
        for key in keys {
            if let Some(engine) = self.engine.at_mut(key) {
                let asks = engine.take_asks();
                self.obey_one(key, asks, events);
            }
        }
    }

    fn obey_one(&mut self, key: WindowKey, asks: Asks, events: &ActiveEventLoop) {
        let zoom = self.engine.at(key).map_or(1.0, Engine::zoom);
        let Some(pane) = self.pane(key) else { return };
        if let Some(title) = asks.title.filter(|title| *title != pane.title) {
            pane.window.set_title(&title);
            pane.title = title;
        }
        if let Some(full) = asks.full_screen {
            let whole = full.then_some(Fullscreen::Borderless(None));
            pane.window.set_fullscreen(whole);
        }
        if let Some(maximized) = asks.maximized {
            pane.window.set_maximized(maximized);
        }
        if let Some((screen, at)) = &asks.position {
            placing::move_to(events, &pane.window, Some(screen), *at);
        }
        if let Some(size) = asks.size {
            // The app counts in the same pixels as everything in the window.
            let size = Size::new(size.width * zoom, size.height * zoom);
            placing::resize(&pane.window, size);
        }
        if let Some(on_top) = asks.on_top {
            pane.set_on_top(on_top);
        }
        if let Some(catches) = asks.catches {
            pane.set_catches(catches);
        }
        if let Some(visible) = asks.visible {
            pane.set_visible(visible, events);
        }
        if asks.minimize {
            pane.window.set_minimized(true);
        }
        if asks.focus {
            pane.window.set_minimized(false);
            pane.window.focus_window();
        }
        let is_dragged = asks.drag && pane.window.drag_window().is_ok();
        if let Some(address) = asks.address
            && let Err(error) = address::open(&address)
        {
            eprintln!("kroma: {address:?} was not opened: {error}");
        }
        if asks.close && key == WindowKey::MAIN {
            events.exit();
        }
        if is_dragged {
            // The window system keeps the mouse now, and won't say when it is let go.
            pane.grip = Grip::default();
            self.handle(key, vec![Event::Left(Pointer::Mouse)], events);
        }
    }

    /// Closes a window, or shows it if the app wants to say something first.
    fn ask_to_close(&mut self, key: WindowKey, events: &ActiveEventLoop) {
        self.handle(key, vec![Event::CloseAsked], events);
        // A minimized window draws nothing, so what was asked for would wait until it is back.
        self.obey(events);
        if let Some(pane) = self.pane(key).filter(|pane| pane.is_hidden())
            && !events.exiting()
        {
            pane.window.set_minimized(false);
            pane.window.focus_window();
        }
    }

    /// Starts over on a new driver, or on another adapter when the old one is gone.
    fn restart_renderer(&mut self, key: WindowKey, events: &ActiveEventLoop) {
        let Some(index) = self.panes.iter().position(|pane| pane.key == key) else {
            return;
        };
        let mut pane = self.panes.remove(index);
        pane.restarts += 1;
        // Two renderers can't share a window, so the old one goes first.
        pane.renderer = None;
        let connected = pane.connect(events, renderers(&self.panes));
        let is_hopeless = pane.restarts >= MOST_RESTARTS;
        if let Some(renderer) = &pane.renderer {
            let adapter = renderer.adapter();
            self.report
                .say(|| format!("the driver was gone, now it draws with {adapter}"));
            if let Some(engine) = self.engine.at_mut(key) {
                engine.set_shows_behind(pane.shows_behind());
            }
            pane.window.request_redraw();
        } else {
            pane.restart_at = Some(Instant::now() + RESTART_AFTER);
        }
        self.panes.insert(index, pane);
        if is_hopeless {
            let hopeless = ShellError::Render(RenderError::KeepsFailing);
            self.fail(events, connected.err().unwrap_or(hopeless));
        }
    }

    fn tell_screen_reader(&mut self, key: WindowKey) {
        let pane = self.panes.iter_mut().find(|pane| pane.key == key);
        if let Some((pane, engine)) = pane.zip(self.engine.at(key)) {
            pane.reader.update(engine, &pane.title);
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

    /// Passes events on to a window, and draws it again if they changed anything.
    fn handle(&mut self, key: WindowKey, news: Vec<Event>, events: &ActiveEventLoop) {
        let pane = self.panes.iter_mut().find(|pane| pane.key == key);
        let Some((pane, engine)) = pane.zip(self.engine.at_mut(key)) else {
            return;
        };
        let mut changed = false;
        for event in news {
            let event = pane.clicks.count(event, Instant::now());
            changed |= engine.handle(event);
        }
        pane.follow(engine);
        if changed {
            self.show_change(key, events);
        }
    }

    /// Draws a window again. One that can't be seen still has to tell the app what happened.
    fn show_change(&mut self, key: WindowKey, events: &ActiveEventLoop) {
        if self.pane(key).is_some_and(|pane| pane.is_hidden()) && self.engine.is_stale() {
            self.engine.update(&mut *self.view, &mut self.text);
            self.settle(events);
        }
        self.redraw(key);
    }

    fn redraw(&self, key: WindowKey) {
        if let Some(pane) = self.panes.iter().find(|pane| pane.key == key) {
            pane.window.request_redraw();
        }
    }

    /// What the clipboard holds for the text field with the keyboard, or for the app.
    fn pasted(&mut self, key: WindowKey) -> Vec<Event> {
        let (Some(engine), Some(clipboard)) = (self.engine.at(key), &mut self.clipboard) else {
            return Vec::new();
        };
        let edits = engine.is_editing();
        let wants_text = edits || engine.wants_pasted_text();
        let text = if wants_text {
            clipboard.read().filter(|text| !text.is_empty())
        } else {
            None
        };
        // A copied table comes as text and as a picture of it. A text field takes the text.
        let wants_image = engine.wants_pasted_image() && !(edits && text.is_some());
        let read_image: fn(&[u8]) -> Option<Image> = self.options.read_image;
        let image = if wants_image {
            clipboard.read_image(read_image)
        } else {
            None
        };
        let text = text.map(|text| Event::Pasted(text.into()));
        let image = image.map(Event::PastedImage);
        text.into_iter().chain(image).collect()
    }

    fn key_pressed(
        &mut self,
        key: WindowKey,
        event: &winit::event::KeyEvent,
        events: &ActiveEventLoop,
    ) {
        let Some(modifiers) = self.pane(key).map(|pane| pane.modifiers) else {
            return;
        };
        if keyboard::asks_for_menu(event, modifiers) {
            self.handle(key, vec![Event::MenuAsked { by_mouse: false }], events);
            return;
        }
        let Some(engine) = self.engine.at_mut(key) else {
            return;
        };
        // A shortcut of the app comes before what the key means to the controls.
        if let Some(shortcut) = keyboard::shortcut(event, modifiers)
            && engine.handle(shortcut)
        {
            self.show_change(key, events);
            return;
        }
        let asked = match keyboard::translate(event, modifiers, engine.repeats_enter()) {
            Asked::Events(events) => events,
            Asked::Paste => self.pasted(key),
        };
        self.handle(key, asked, events);
    }

    /// Does whatever has waited until now.
    fn keep_time(&mut self, events: &ActiveEventLoop) {
        let now = Instant::now();
        let is_due = |when: &mut Instant| *when <= now;
        if self.refresh_at.take_if(is_due).is_some() {
            self.renew(events);
        }
        if self.screens_at.take_if(is_due).is_some() {
            self.find_screens(events);
            if self.engine.is_stale() {
                self.renew(events);
            }
        }
        let keys: Vec<WindowKey> = self.panes.iter().map(|pane| pane.key).collect();
        for key in keys {
            self.keep_time_of(key, now, events);
        }
    }

    fn keep_time_of(&mut self, key: WindowKey, now: Instant, events: &ActiveEventLoop) {
        let pane = self.panes.iter_mut().find(|pane| pane.key == key);
        let Some((pane, engine)) = pane.zip(self.engine.at_mut(key)) else {
            return;
        };
        let is_due = |when: &mut Instant| *when <= now;
        let mut changed = false;
        if pane.blink_at.take_if(is_due).is_some() {
            engine.blink();
            changed = true;
        }
        if let Some((id, _)) = pane.tip_at.filter(|(_, when)| *when <= now) {
            engine.show_tip(id);
            pane.tip_at = None;
            changed = true;
        }
        if changed {
            pane.window.request_redraw();
        }
        if pane.looks_at().is_some_and(|when| when <= now) {
            if self.mouse.is_none() {
                self.mouse = Mouse::connect(&pane.window);
            }
            if pane.look(self.mouse.as_ref(), engine) {
                self.handle(key, vec![Event::Left(Pointer::Mouse)], events);
            }
        }
        let pane = self.pane(key);
        if pane.is_some_and(|pane| pane.restart_at.take_if(is_due).is_some()) {
            self.restart_renderer(key, events);
        }
    }

    /// Sleeps until something happens or the next thing is due.
    fn rest(&mut self, events: &ActiveEventLoop) {
        if !self.engine.wants_screens() {
            self.screens_at = None;
        } else if self.screens_at.is_none() {
            self.screens_at = Some(Instant::now() + LOOK_FOR_SCREENS);
        }
        let of_panes = self.panes.iter().flat_map(|pane| {
            let tip_at = pane.tip_at.map(|(_, when)| when);
            [pane.blink_at, tip_at, pane.restart_at, pane.looks_at()]
        });
        let next = of_panes
            .chain([self.refresh_at, self.screens_at])
            .flatten()
            .min();
        events.set_control_flow(next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }

    fn close_all(&mut self) {
        self.engine.everywhere(&mut |window| {
            window.set_window_handle(None);
            false
        });
        self.clipboard = None;
        self.mouse = None;
        self.panes.clear();
    }
}

fn renderers(panes: &[Pane]) -> impl Iterator<Item = &WindowRenderer> {
    panes.iter().filter_map(|pane| pane.renderer.as_ref())
}

impl ApplicationHandler<Message> for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if !self.panes.is_empty() {
            return;
        }
        self.find_screens(events);
        match self.open_pane(WindowKey::MAIN, self.options.window.clone(), events) {
            Ok(()) => self.settle(events),
            Err(error) => self.fail(events, error),
        }
    }

    /// Phones take the screen away from an app in the background.
    fn suspended(&mut self, _: &ActiveEventLoop) {
        self.close_all();
    }

    /// The windows go while the connection to the window system is still there.
    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.close_all();
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        #[cfg(target_os = "android")]
        {
            use winit::platform::android::ActiveEventLoopExtAndroid;
            if self.panes.is_empty() && crate::android::screen_is_gone(events.android_app()) {
                events.exit();
            }
        }
        self.rest(events);
    }

    fn new_events(&mut self, events: &ActiveEventLoop, cause: StartCause) {
        if let StartCause::ResumeTimeReached { .. } = cause {
            self.keep_time(events);
        }
    }

    fn user_event(&mut self, events: &ActiveEventLoop, message: Message) {
        let message = match message {
            Message::Reader(message) => message,
            Message::Wake => {
                self.renew(events);
                return;
            }
        };
        let window = ScreenReader::window_of(&message);
        let Some(key) = self
            .panes
            .iter()
            .find(|pane| pane.id() == window)
            .map(|pane| pane.key)
        else {
            return;
        };
        let request = self
            .engine
            .at(key)
            .and_then(|engine| ScreenReader::read(&message, engine));
        match request {
            Some(Request::Describe) => self.tell_screen_reader(key),
            Some(Request::Act(event)) => self.handle(key, vec![event], events),
            None => {}
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, window: WindowId, event: WindowEvent) {
        let Some(pane) = self.panes.iter_mut().find(|pane| pane.id() == window) else {
            return;
        };
        let key = pane.key;
        pane.reader.window_changed(&pane.window, &event);
        let zoom = self.engine.at(key).map_or(1.0, Engine::zoom);
        let scale = pane.window.scale_factor() * f64::from(zoom);
        if pane.has_own_edges() && pane.is_resized_by(&event) {
            self.handle(key, vec![Event::Left(Pointer::Mouse)], events);
            return;
        }
        match event {
            WindowEvent::RedrawRequested => {
                self.draw(key, events);
                self.settle(events);
            }
            WindowEvent::CloseRequested => self.ask_to_close(key, events),
            WindowEvent::Moved(_) => {
                self.find_place(key, events);
                self.show_news(key, events);
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                pane.renew_catches();
                let full = pane.window.fullscreen().is_some();
                let maximized = pane.window.is_maximized();
                if let Some(engine) = self.engine.at_mut(key) {
                    engine.set_full_screen(full);
                    engine.set_maximized(maximized);
                }
                self.find_place(key, events);
                self.redraw(key);
            }
            WindowEvent::ThemeChanged(theme) => {
                self.follow_system_theme(Some(theme));
                self.show_news(key, events);
            }
            #[cfg(target_os = "android")]
            event if events::is_back(&event) => {
                use winit::platform::android::ActiveEventLoopExtAndroid;
                crate::android::step_back(events.android_app());
            }
            // The user may have been in the system's settings, or have looked at another window.
            WindowEvent::Focused(true) => {
                let calm = calm::is_wanted(events);
                self.engine.everywhere(&mut |window| {
                    window.set_calm(calm);
                    false
                });
                self.handle(key, vec![Event::Returned], events);
                self.redraw(key);
            }
            WindowEvent::Occluded(covered) => {
                pane.covered = covered;
                if !covered {
                    self.redraw(key);
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                let modifiers = modifiers.state();
                pane.modifiers = modifiers;
                let held = Event::Held(keyboard::held(modifiers));
                let all = Event::Modifiers(keyboard::modifiers(modifiers));
                self.handle(key, vec![held, all], events);
            }
            // Such a key was held already when the window got the keyboard, and pressed elsewhere.
            WindowEvent::KeyboardInput {
                event: pressed,
                is_synthetic: true,
                ..
            } if pressed.state.is_pressed() => {}
            WindowEvent::KeyboardInput { event, .. } => self.key_pressed(key, &event, events),
            event => {
                let shift = pane.modifiers.shift_key();
                let news = events::translate(&event, scale, shift);
                let news = pane.grip.sort(news);
                self.handle(key, news, events);
                // The window only follows the mouse if it is told at once.
                self.obey(events);
            }
        }
    }
}

impl App {
    /// Lets the app's code hear what the system said, if it wants to know.
    fn show_news(&mut self, key: WindowKey, events: &ActiveEventLoop) {
        if self.engine.is_stale() {
            self.show_change(key, events);
        }
    }
}
