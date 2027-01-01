//! One window: what it draws with, and what it was told last.

use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use kroma_core::cursor::Cursor;
use kroma_core::engine::{Engine, WindowKey};
use kroma_core::geometry::{Area, Point, Size};
use kroma_core::id::Id;
use kroma_core::image::Image;
use kroma_core::window::{Catches, WindowSettings};
use kroma_render::{Target, WindowRenderer};
use winit::dpi::{LogicalPosition, LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::keyboard::ModifiersState;
use winit::window::{CursorIcon, Icon, ResizeDirection, Window, WindowId, WindowLevel};

use crate::clicks::Clicks;
use crate::grip::Grip;
use crate::reader::{Message, ScreenReader};
use crate::{ShellError, WindowHandle, edges, native, placing};

/// Near a window that lets some clicks through, the mouse is looked at this often.
const LOOK_NEARBY: Duration = Duration::from_millis(15);
/// Farther away, this is often enough to notice that it comes closer.
const LOOK_FAR: Duration = Duration::from_millis(100);
/// How far away that is, in logical pixels.
const NEARBY: f32 = 100.0;

/// A window that is open.
pub(crate) struct Pane {
    pub key: WindowKey,
    pub window: Arc<Window>,
    /// Nothing while the graphics driver is gone.
    pub renderer: Option<WindowRenderer>,
    pub reader: ScreenReader,
    pub modifiers: ModifiersState,
    pub clicks: Clicks,
    pub grip: Grip,
    pub last_frame: Option<Instant>,
    /// When the caret has to blink next.
    pub blink_at: Option<Instant>,
    /// What waits to show a few words, and when it does.
    pub tip_at: Option<(Id, Instant)>,
    /// When to look for a graphics driver again.
    pub restart_at: Option<Instant>,
    pub restarts: u32,
    /// Whether other windows lie over all of it, as far as the system says so.
    pub covered: bool,
    /// The words in the title bar now.
    pub title: String,
    /// Whether it was opened to show what is behind it.
    see_through: bool,
    /// What the app said about it last.
    settings: WindowSettings,
    is_visible: bool,
    /// Where the window was when it was hidden.
    hidden_at: Option<PhysicalPosition<i32>>,
    /// Whether it was maximized then, or is to start that way.
    is_maximized: bool,
    is_on_top: bool,
    /// What the window was told last, so it only hears about changes.
    cursor: Cursor,
    /// The edge under the mouse, if the window has no frame of the system to take instead.
    edge: Option<ResizeDirection>,
    caret: Option<Area>,
    takes_text: bool,
    catches: Catches,
    /// Whether clicks go through right now.
    lets_through: bool,
    /// Whether they ever did.
    has_let_through: bool,
    /// When to look next where the mouse is, if that decides who gets a click.
    look_at: Option<Instant>,
}

impl Pane {
    /**
        Opens a window. It stays hidden until its first frame is ready, so it never flashes white.
        `see_through` is whether to try to show what is behind it.
    */
    pub fn open<'a>(
        key: WindowKey,
        settings: WindowSettings,
        events: &ActiveEventLoop,
        proxy: EventLoopProxy<Message>,
        others: impl IntoIterator<Item = &'a WindowRenderer>,
        see_through: bool,
    ) -> Result<Self, ShellError> {
        let mut attributes = native::prepare(attributes(&settings), &settings, see_through);
        attributes = attributes.with_transparent(see_through);
        if let Some(place) = placing::wanted(events, &settings) {
            attributes = attributes.with_position(place);
        }
        let window = events
            .create_window(attributes)
            .map_err(|error| ShellError::NoWindow(error.to_string()))?;
        let window = Arc::new(window);
        let reader = ScreenReader::new(events, &window, proxy);
        if !is_plain(&settings) {
            placing::place(events, &window, &settings);
        }
        let mut pane = Self {
            key,
            renderer: None,
            reader,
            modifiers: ModifiersState::empty(),
            clicks: Clicks::default(),
            grip: Grip::default(),
            last_frame: None,
            blink_at: None,
            tip_at: None,
            restart_at: None,
            restarts: 0,
            covered: false,
            title: settings.title.clone(),
            see_through,
            is_visible: settings.visible,
            hidden_at: None,
            is_maximized: settings.maximized,
            is_on_top: settings.on_top,
            cursor: Cursor::default(),
            edge: None,
            caret: None,
            takes_text: false,
            catches: Catches::Everything,
            lets_through: false,
            has_let_through: false,
            look_at: None,
            window,
            settings,
        };
        pane.connect(events, others)?;
        pane.set_catches(pane.settings.catches);
        Ok(pane)
    }

    /// Connects the window to the GPU, together with other windows if that works.
    pub fn connect<'a>(
        &mut self,
        events: &ActiveEventLoop,
        others: impl IntoIterator<Item = &'a WindowRenderer>,
    ) -> Result<(), ShellError> {
        let pixels = self.window.inner_size();
        let target = Target {
            window: self.window.clone(),
            display: Some(Box::new(events.owned_display_handle())),
            size: (pixels.width, pixels.height),
            see_through: self.see_through,
        };
        self.renderer = Some(WindowRenderer::new(target, others)?);
        Ok(())
    }

    /// Whether a window that was opened to show what is behind it has to be an ordinary one.
    /// On Windows, one made for that shows nothing at all when it draws with OpenGL.
    pub fn has_to_be_plain(&self) -> bool {
        let renderer = self.renderer.as_ref();
        cfg!(target_os = "windows")
            && self.see_through
            && renderer.is_some_and(|renderer| !renderer.is_see_through())
    }

    /// Whether what is behind the window can show.
    pub fn shows_behind(&self) -> bool {
        let renderer = self.renderer.as_ref();
        renderer.is_some_and(WindowRenderer::is_see_through) && native::shows_behind(&self.window)
    }

    /// Shows the window for the first time, if the app wants that.
    pub fn appear(&self) {
        if self.is_visible {
            native::show(&self.window, self.manner());
        }
    }

    fn manner(&self) -> native::Manner {
        native::Manner {
            on_top: self.is_on_top,
            covers_screen: self.settings.covers_screen,
            maximized: self.is_maximized,
            in_taskbar: self.settings.in_taskbar,
            takes_focus: self.settings.takes_focus,
        }
    }

    pub fn id(&self) -> WindowId {
        self.window.id()
    }

    pub fn handle(&self) -> Rc<WindowHandle> {
        Rc::new(WindowHandle(self.window.clone()))
    }

    /// Whether nobody can see the window, so what moves in it can rest.
    pub fn is_hidden(&self) -> bool {
        self.covered || !self.is_visible || self.window.is_minimized() == Some(true)
    }

    /// Whether the window can only have these settings if it is opened anew.
    pub fn has_to_reopen_for(&self, settings: &WindowSettings) -> bool {
        self.settings.transparent != settings.transparent
    }

    /// Makes the window what the app says now. What stayed the same is left to the user.
    pub fn follow_settings(&mut self, settings: &WindowSettings, events: &ActiveEventLoop) {
        if self.settings == *settings {
            return;
        }
        let old = std::mem::replace(&mut self.settings, settings.clone());
        let window = &self.window;
        if old.title != settings.title {
            self.title.clone_from(&settings.title);
            window.set_title(&settings.title);
        }
        if old.smallest != settings.smallest {
            window.set_min_inner_size(settings.smallest.map(logical));
        }
        if can_resize(&old) != can_resize(settings) {
            window.set_resizable(can_resize(settings));
        }
        if old.icon != settings.icon {
            window.set_window_icon(settings.icon.as_ref().and_then(icon));
        }
        if has_frame(&old) != has_frame(settings) {
            window.set_decorations(has_frame(settings));
        }
        if old.on_top != settings.on_top {
            window.set_window_level(level(settings.on_top));
            self.is_on_top = settings.on_top;
        }
        if old.in_taskbar != settings.in_taskbar {
            native::set_in_taskbar(window, settings.in_taskbar);
        }
        if old.shadow != settings.shadow {
            native::set_shadow(window, settings.shadow, settings.transparent);
        }
        if old.maximized != settings.maximized {
            window.set_maximized(settings.maximized);
        }
        if old.covers_screen && !settings.covers_screen && !native::set_covers(window, false) {
            window.set_fullscreen(None);
        }
        let place = |settings: &WindowSettings| {
            let WindowSettings {
                position,
                covers_screen,
                ..
            } = *settings;
            (position, covers_screen, settings.screen.clone())
        };
        if place(&old) != place(settings) {
            placing::place(events, window, settings);
        } else if old.size != settings.size && !settings.covers_screen {
            placing::resize(window, settings.size);
        }
        if old.catches != settings.catches {
            self.set_catches(settings.catches);
        }
        if old.visible != settings.visible {
            self.set_visible(settings.visible, events);
        }
    }

    pub fn set_visible(&mut self, visible: bool, events: &ActiveEventLoop) {
        if self.is_visible == visible {
            return;
        }
        self.is_visible = visible;
        if visible {
            native::show(&self.window, self.manner());
            if self.settings.covers_screen {
                placing::place(events, &self.window, &self.settings);
            } else if let Some(at) = self.hidden_at.take()
                && cfg!(target_os = "linux")
                && !self.is_maximized
            {
                // Some desktops put a window somewhere else when it comes back.
                self.window.set_outer_position(at);
            }
            self.window.request_redraw();
            // It may have been hidden with other settings, or never seen until now.
            self.look_at = self.look_at.map(|_| Instant::now());
        } else {
            self.hidden_at = self.window.outer_position().ok();
            self.is_maximized = self.window.is_maximized();
            self.window.set_visible(false);
        }
    }

    pub fn set_on_top(&mut self, on_top: bool) {
        self.is_on_top = on_top;
        self.window.set_window_level(level(on_top));
    }

    /// Whether the user can take the window by its edges, because it has no frame.
    pub fn has_own_edges(&self) -> bool {
        !has_frame(&self.settings) && can_resize(&self.settings)
    }

    /// Sets which clicks the window takes.
    pub fn set_catches(&mut self, catches: Catches) {
        if self.catches == catches {
            return;
        }
        self.catches = catches;
        self.look_at = (catches == Catches::Contents).then(Instant::now);
        self.let_through(catches == Catches::Nothing);
    }

    fn let_through(&mut self, lets_through: bool) {
        if self.lets_through == lets_through {
            return;
        }
        match self.window.set_cursor_hittest(!lets_through) {
            Ok(()) => {
                self.lets_through = lets_through;
                self.has_let_through |= lets_through;
            }
            Err(error) => {
                eprintln!("kroma: clicks can't go through the window here: {error}");
                self.look_at = None;
            }
        }
    }

    /// When to call [`Pane::look`] next.
    pub fn looks_at(&self) -> Option<Instant> {
        self.look_at.filter(|_| self.is_visible)
    }

    /**
        Finds out whether the mouse is on something in the window, and lets clicks through if not.
        Returns whether the mouse has just left what the window shows.
    */
    pub fn look(&mut self, mouse: Option<&native::Mouse>, engine: &Engine) -> bool {
        let Some(at) = mouse.and_then(|mouse| mouse.over(&self.window)) else {
            // Without an answer, a window that nobody can click is the greater trouble.
            self.look_at = None;
            self.let_through(false);
            return false;
        };
        let size: LogicalSize<f32> = self
            .window
            .inner_size()
            .to_logical(self.window.scale_factor());
        let inside = Area::new(0.0, 0.0, size.width, size.height);
        let is_near = inside.distance_to(at) < NEARBY;
        self.look_at = Some(Instant::now() + if is_near { LOOK_NEARBY } else { LOOK_FAR });
        let was_through = self.lets_through;
        let within = Point::new(at.x / engine.zoom(), at.y / engine.zoom());
        self.let_through(!(inside.contains(at) && engine.is_solid_at(within)));
        self.lets_through && !was_through
    }

    /**
        The system measures the part that takes clicks once, so a new size needs a new answer. Some
        desktops also don't notice what was said before the window showed for the first time.
    */
    pub fn renew_catches(&mut self) {
        if cfg!(target_os = "linux") && self.has_let_through {
            // It worked before, or clicks would never have gone through.
            drop(self.window.set_cursor_hittest(!self.lets_through));
        }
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
    pub fn is_resized_by(&mut self, event: &WindowEvent) -> bool {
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

    /// Tells the window what the mouse looks like, and where letters are typed if anywhere.
    pub fn follow(&mut self, engine: &Engine) {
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
        let zoom = engine.zoom();
        let caret = engine.caret().map(|caret| {
            Area::new(
                caret.x * zoom,
                caret.y * zoom,
                caret.width * zoom,
                caret.height * zoom,
            )
        });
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

/// Whether the system may put the window where it likes, and nothing more has to be said.
fn is_plain(settings: &WindowSettings) -> bool {
    settings.position.is_none() && settings.screen.is_none() && !settings.covers_screen
}

/// A window that covers a screen has nothing to take it by.
fn has_frame(settings: &WindowSettings) -> bool {
    settings.decorations && !settings.covers_screen
}

fn can_resize(settings: &WindowSettings) -> bool {
    settings.resizable && !settings.covers_screen
}

fn level(on_top: bool) -> WindowLevel {
    if on_top {
        WindowLevel::AlwaysOnTop
    } else {
        WindowLevel::Normal
    }
}

fn logical(size: Size) -> LogicalSize<f32> {
    LogicalSize::new(size.width, size.height)
}

fn attributes(settings: &WindowSettings) -> winit::window::WindowAttributes {
    let mut attributes = Window::default_attributes()
        .with_title(&settings.title)
        .with_maximized(settings.maximized)
        .with_decorations(has_frame(settings))
        .with_resizable(can_resize(settings))
        .with_window_level(level(settings.on_top))
        .with_active(settings.takes_focus)
        .with_window_icon(settings.icon.as_ref().and_then(icon))
        .with_visible(false);
    // An app on a phone always has the whole screen. iOS would cut it to this size.
    if !cfg!(any(target_os = "ios", target_os = "android")) {
        attributes = attributes.with_inner_size(logical(settings.size));
    }
    if let Some(smallest) = settings.smallest {
        attributes = attributes.with_min_inner_size(logical(smallest));
    }
    attributes
}

fn icon(image: &Image) -> Option<Icon> {
    let icon = Icon::from_rgba(image.pixels().to_vec(), image.width(), image.height());
    icon.map_err(|error| eprintln!("kroma: the window's icon can't be used: {error}"))
        .ok()
}
