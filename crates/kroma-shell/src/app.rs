//! The running window: events come in, frames go out, and nothing happens in between.

use std::sync::Arc;
use std::time::{Duration, Instant};

use kroma_core::engine::{Engine, View, Viewport};
use kroma_core::geometry::Size;
use kroma_core::theme::Theme;
use kroma_render::{Scene, Shown, WindowRenderer};
use kroma_text::Text;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy};
use winit::keyboard::ModifiersState;
use winit::window::{Theme as SystemTheme, Window, WindowId};

use crate::reader::{Message, Request, ScreenReader};
use crate::{Options, ShellError, events};

/// The first frame after a rest moves this far, since nothing was measured before it.
const FIRST_STEP: Duration = Duration::from_millis(8);
/// A driver that keeps failing gets this many new starts in a row before Kroma gives up.
const MOST_RESTARTS: u32 = 3;

/// What exists while the window is open.
struct Open {
    window: Arc<Window>,
    renderer: WindowRenderer,
    reader: ScreenReader,
}

pub(crate) struct App {
    options: Options,
    text: Text,
    view: Box<View<'static>>,
    proxy: EventLoopProxy<Message>,
    engine: Engine,
    open: Option<Open>,
    modifiers: ModifiersState,
    last_frame: Option<Instant>,
    restarts: u32,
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
            last_frame: None,
            restarts: 0,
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
        let attributes = Window::default_attributes()
            .with_title(&self.options.title)
            .with_inner_size(LogicalSize::new(width, height))
            .with_visible(false);
        let window = events
            .create_window(attributes)
            .map_err(|error| ShellError::NoWindow(error.to_string()))?;
        let window = Arc::new(window);
        let reader = ScreenReader::new(events, &window, self.proxy.clone());
        let renderer = connect(events, &window)?;
        self.follow_system_theme(window.theme());
        self.open = Some(Open {
            window,
            renderer,
            reader,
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
        let pixels = open.window.inner_size();
        // A minimized window has no size, and there is nothing to draw in it.
        if pixels.width == 0 || pixels.height == 0 {
            return;
        }
        let scale = open.window.scale_factor() as f32;
        let size = Size::new(pixels.width as f32 / scale, pixels.height as f32 / scale);
        let now = Instant::now();
        let elapsed = self.last_frame.map_or(FIRST_STEP, |last| now - last);
        let frame = self.engine.frame(
            &mut *self.view,
            &mut self.text,
            Viewport { size, scale },
            elapsed,
        );
        let scene = Scene {
            primitives: frame.primitives,
            background: frame.background,
            scale,
        };
        open.renderer.resize(pixels.width, pixels.height);
        let shown = open
            .renderer
            .draw(scene, &mut self.text, || open.window.pre_present_notify());

        let (moving, wake_after) = (frame.moving, frame.wake_after);
        self.last_frame = moving.then_some(now);
        events.set_control_flow(match wake_after {
            Some(delay) => ControlFlow::WaitUntil(now + delay),
            None => ControlFlow::Wait,
        });
        if shown == Shown::TryAgain || (moving && shown == Shown::Yes) {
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
        self.outcome = Err(error);
        events.exit();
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
        if let StartCause::ResumeTimeReached { .. } = cause {
            self.engine.refresh();
            self.redraw();
        }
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
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            event => {
                let mut changed = false;
                for event in events::translate(&event, scale, self.modifiers.shift_key()) {
                    changed |= self.engine.handle(event);
                }
                if changed {
                    self.redraw();
                }
            }
        }
    }
}
