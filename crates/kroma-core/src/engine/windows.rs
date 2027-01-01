//! The other windows of an app. Each one is an engine of its own inside the one that opened it.

use std::hash::Hash;
use std::panic::Location;
use std::rc::Rc;

use super::{Engine, Viewport, solid};
use crate::builder::Builder;
use crate::geometry::{Insets, Point};
use crate::id::Id;
use crate::text::TextEngine;
use crate::theme::Theme;
use crate::window::{Screen, WindowSettings};

/// Which of an app's windows is meant.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct WindowKey(Option<Id>);

impl WindowKey {
    /// The window that the app starts with.
    pub const MAIN: Self = Self(None);
}

/// A window that another one opened.
pub(crate) struct Child {
    id: Id,
    settings: WindowSettings,
    engine: Box<Engine>,
    /// Whether the app's code still wants it.
    described: bool,
}

/// The windows that one window opened.
#[derive(Default)]
pub(crate) struct Children {
    list: Vec<Child>,
    /// Whether the system can't show more than one window.
    pub are_impossible: bool,
    /// Whether the code was told that a window was closed.
    told: bool,
    /// Whether a font was added, which can change every text.
    pub fonts_added: bool,
}

impl Children {
    /// Starts over, before the code of the window that opened them runs.
    pub fn begin(&mut self) {
        for child in &mut self.list {
            child.described = false;
        }
    }

    /// Takes out a window to describe it.
    fn take(&mut self, id: Id) -> Option<Child> {
        let index = self.list.iter().position(|child| child.id == id)?;
        Some(self.list.remove(index))
    }
}

impl Builder<'_> {
    /**
        Describes another window, which is open for as long as `open` is true. `place` is where in
        the app's code that happens, and tells one window from another together with the key.
    */
    pub fn open_window(
        &mut self,
        place: &'static Location<'static>,
        settings: WindowSettings,
        open: &mut bool,
        content: impl FnOnce(&mut Builder),
    ) {
        let id = self.window_id((place.file(), place.line(), place.column()));
        if self.windows.are_impossible && *open {
            *open = false;
            self.windows.told = true;
        }
        if !*open {
            return;
        }
        let mut child = self.windows.take(id).unwrap_or_else(|| self.new_child(id));
        if std::mem::take(&mut child.engine.asks.close) {
            // An app that doesn't let go of it describes it again right after this.
            *open = false;
            self.windows.told = true;
            self.windows.list.push(child);
            return;
        }
        child.described = true;
        child.engine.is_clear = settings.transparent;
        if !child.engine.has_own_theme {
            child.engine.theme = self.theme.clone();
        }
        let unzoomed = *child.engine.unzoomed.get_or_insert(Viewport {
            size: settings.first_size(),
            scale: self.scale / self.zoom,
            covered: Insets::default(),
        });
        let viewport = unzoomed.zoomed(child.engine.zoom);
        child.settings = settings;
        let mut content = Some(content);
        let mut view = |builder: &mut Builder| {
            if let Some(content) = content.take() {
                content(builder);
            }
        };
        child.engine.run_view(&mut view, self.engine, viewport);
        self.windows.list.push(child);
    }

    /// Tells a window from the others that the same place in the code opened.
    fn window_id(&mut self, place: impl Hash) -> Id {
        let name = (self.open_id(), place, self.next_key.take());
        let id = self.own.child(name);
        let described = &self.windows.list;
        let mut again = 0;
        let mut own = id;
        while described
            .iter()
            .any(|child| child.id == own && child.described)
        {
            again += 1;
            own = id.child(again);
        }
        own
    }

    fn new_child(&self, id: Id) -> Child {
        let mut engine = Engine::new(Theme::clone(&self.theme));
        engine.own = id;
        engine.waker = self.waker.clone();
        engine.clock.is_calm = self.clock.is_calm;
        engine.screens = self.screens.clone();
        engine.wants_frame = true;
        // Its layout is needed before its first frame, and texts are measured for a scale.
        engine.text.begin_frame(self.scale / self.zoom);
        Child {
            id,
            settings: WindowSettings::new(String::new()),
            engine: Box::new(engine),
            described: true,
        }
    }
}

impl Engine {
    /// The windows that are open besides this one, and what they should be like.
    pub fn windows(&self) -> Vec<(WindowKey, &WindowSettings)> {
        let mut found = Vec::new();
        self.collect(&mut found);
        found
    }

    fn collect<'a>(&'a self, found: &mut Vec<(WindowKey, &'a WindowSettings)>) {
        for child in &self.windows.list {
            found.push((WindowKey(Some(child.id)), &child.settings));
            child.engine.collect(found);
        }
    }

    /// One of the windows, if it is still open.
    pub fn at(&self, key: WindowKey) -> Option<&Engine> {
        let Some(id) = key.0 else { return Some(self) };
        self.windows.list.iter().find_map(|child| {
            if child.id == id {
                Some(&*child.engine)
            } else {
                child.engine.at(key)
            }
        })
    }

    /// One of the windows, to tell it something.
    pub fn at_mut(&mut self, key: WindowKey) -> Option<&mut Engine> {
        let Some(id) = key.0 else { return Some(self) };
        self.windows.list.iter_mut().find_map(|child| {
            if child.id == id {
                Some(&mut *child.engine)
            } else {
                child.engine.at_mut(key)
            }
        })
    }

    /// Does something with this window and all others. Returns whether any of them said yes.
    pub fn everywhere(&mut self, act: &mut dyn FnMut(&mut Engine) -> bool) -> bool {
        let mut any = act(self);
        for child in &mut self.windows.list {
            any |= child.engine.everywhere(act);
        }
        any
    }

    /// Says that the system shows one window at most, as a phone does.
    pub fn allow_one_window(&mut self) {
        self.windows.are_impossible = true;
    }

    /// Lets go of the windows that the app's code left out.
    pub(super) fn close_forgotten(&mut self) {
        self.windows.list.retain(|child| child.described);
    }

    /**
        Notes that the app's code has seen the news in this window and in those it opened. Returns
        whether there was any, so that the code has to run once more.
    */
    pub(super) fn finish_pass(&mut self) -> bool {
        // What came before a text field doesn't know yet what the user did in it.
        self.acted_with = None;
        let others = self.popups.finish() | self.news.finish();
        let others = others | self.take_theme() | self.take_zoom();
        let others = others | self.hear_close() | std::mem::take(&mut self.windows.told);
        let own = self.input.finish_interactions() | self.editors.take_acted() | others;
        self.windows.list.iter_mut().fold(own, |any, child| {
            any | (child.described && (child.engine.finish_pass() | child.engine.asks.close))
        })
    }

    /// Whether the app's code has to run again for any window.
    pub fn is_stale(&self) -> bool {
        self.stale
            || self
                .windows
                .list
                .iter()
                .any(|child| child.engine.is_stale())
    }

    /**
        The windows that look different since their last frame, because the app's code ran for
        another one. They need a frame of their own.
    */
    pub fn take_changed(&mut self, text: &mut dyn TextEngine) -> Vec<WindowKey> {
        let mut changed = Vec::new();
        if self.has_changed(text) {
            changed.push(WindowKey::MAIN);
        }
        self.collect_changed(text, &mut changed);
        changed
    }

    fn collect_changed(&mut self, text: &mut dyn TextEngine, changed: &mut Vec<WindowKey>) {
        for child in &mut self.windows.list {
            if child.engine.has_changed(text) {
                changed.push(WindowKey(Some(child.id)));
            }
            child.engine.collect_changed(text, changed);
        }
    }

    fn has_changed(&mut self, text: &mut dyn TextEngine) -> bool {
        if !std::mem::take(&mut self.was_described) {
            return std::mem::take(&mut self.wants_frame);
        }
        let Some(viewport) = self.viewport else {
            return std::mem::take(&mut self.wants_frame);
        };
        let before = std::mem::take(&mut self.primitives);
        let moving = self.advance(0.0);
        self.paint(text, viewport);
        std::mem::take(&mut self.wants_frame)
            || moving
            || self.clock.runs_on
            || before != self.primitives
            || self.shown_background != self.background()
    }

    /// Tells what screens there are, if that is news.
    pub fn set_screens(&mut self, screens: &Rc<[Screen]>) {
        self.everywhere(&mut |window| {
            if window.screens != *screens {
                window.screens = screens.clone();
                window.note_news(window.watched.screens);
            }
            false
        });
    }

    /// Whether the app's code asked for the screens, so that it should hear about new ones.
    pub fn wants_screens(&mut self) -> bool {
        self.everywhere(&mut |window| window.watched.screens)
    }

    /// Tells where the window is on its screen.
    pub fn set_position(&mut self, screen: Option<Screen>, position: Option<Point>) {
        if self.position != position || self.screen != screen {
            self.position = position;
            self.screen = screen;
            self.note_news(self.watched.position);
        }
    }

    /// Whether something is drawn at a point or can be used there, or the user holds something.
    pub fn is_solid_at(&self, at: Point) -> bool {
        if self.carry.is_some() || self.input.is_holding() {
            return true;
        }
        self.targets.iter().any(|target| target.contains(at))
            || self
                .primitives
                .iter()
                .any(|primitive| solid::covers(primitive, at))
    }
}
