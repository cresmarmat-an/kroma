//! Runs the app's code, works out the frame and remembers what has to last until the next one.

mod asks;
mod carry;
mod editing;
mod place;
mod popups;
mod scrolling;
mod solid;
mod tips;
mod typing;
mod windows;

use std::any::Any;
use std::collections::HashSet;
use std::ops::RangeInclusive;
use std::rc::Rc;
use std::time::Duration;

use crate::builder::{Builder, Clock, Stretch, Watched};
use crate::color::{CLEAR, Color};
use crate::cursor::Cursor;
use crate::edit::Editors;
use crate::element::{Element, Node, Tree};
use crate::geometry::{Area, Insets, Point, Size};
use crate::hash::FastMap;
use crate::id::Id;
use crate::input::{Changes, Event, Held, Input, Key, Modifiers, Pointer, Sense, Target};
use crate::layout::{Align, BoxLayout, LayoutBox, Solver};
use crate::look::{Field, State};
use crate::motion::Spring;
use crate::paint::{CARET_WIDTH, Clip, NUMBER_GAP, Own, Painter, Primitive, SELECTION_OPACITY};
use crate::popup::Popups;
use crate::scroll::{HANDLE_CORNER, Scrolls, Want, across_of};
use crate::semantics::{Role, SemanticNode};
use crate::style::{Behind, Blend, Visual};
use crate::text::{TextCache, TextEngine, TextSpec};
use crate::theme::Theme;
use crate::transform::STILL;
use crate::wake::Waker;
use crate::window::Screen;
pub use asks::Asks;
pub(crate) use asks::News;
pub(crate) use carry::Carry;
use editing::Blink;
use place::Place;
use popups::Layer;
use tips::Tips;
pub(crate) use windows::Children;
pub use windows::WindowKey;

/// How much larger or smaller than usual an app can make everything in a window.
pub const ZOOMS: RangeInclusive<f32> = 0.25..=5.0;

/// The window as the app sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    /// Size in logical pixels.
    pub size: Size,
    /// Physical pixels in one logical pixel.
    pub scale: f32,
    /// How much of each side something else covers, such as the clock of a phone.
    pub covered: Insets,
}

impl Viewport {
    /// The same window with everything in it larger, so that less fits in.
    pub fn zoomed(self, zoom: f32) -> Self {
        let Self {
            size,
            scale,
            covered,
        } = self;
        Self {
            size: Size::new(size.width / zoom, size.height / zoom),
            scale: scale * zoom,
            covered: Insets {
                left: covered.left / zoom,
                top: covered.top / zoom,
                right: covered.right / zoom,
                bottom: covered.bottom / zoom,
            },
        }
    }
}

/// A finished frame.
pub struct Frame<'a> {
    /// What to draw, from back to front.
    pub primitives: &'a [Primitive],
    /// Physical pixels in one logical pixel, with the app's zoom.
    pub scale: f32,
    /// What is behind everything.
    pub background: Color,
    /// Whether something is on its way to a place where it will rest.
    pub moving: bool,
    /// Whether something moves that never comes to rest by itself.
    pub running: bool,
    /// When to make another frame if nothing happens before.
    pub wake_after: Option<Duration>,
    /// When to call [`Engine::blink`] and make another frame, if nothing happens before.
    pub blink_after: Option<Duration>,
    /**
        An element that has a few words to show. Call [`Engine::show_tip`] with it if this frame
        and the ones after it have named the same one for [`TIP_DELAY`], and make another frame.
    */
    pub tip: Option<Id>,
}

/// How long the mouse has to rest on something before its words show.
pub const TIP_DELAY: Duration = Duration::from_millis(600);

/// Smooth values of one element.
#[derive(Clone, Copy)]
struct Motion {
    hover: Spring,
    press: Spring,
    on: Spring,
    /// How far a popup has opened.
    opened: Spring,
}

/// Code that describes the window.
pub type View<'a> = dyn FnMut(&mut Builder) + 'a;

/// One window's worth of elements, input and movement. It knows no window system and no GPU.
pub struct Engine {
    theme: Rc<Theme>,
    tree: Tree,
    input: Input,
    targets: Vec<Target>,
    /// What could be hit if no popup covered it.
    behind: Vec<Target>,
    popups: Popups,
    layers: Vec<Layer>,
    tips: Tips,
    solver: Solver,
    boxes: Vec<LayoutBox>,
    areas: Vec<Area>,
    resting: Vec<Place>,
    places: Vec<Place>,
    text: TextCache,
    motions: FastMap<Id, Motion>,
    scrolls: Scrolls,
    editors: Editors,
    blink: Blink,
    /// Whether the window has the keyboard.
    active: bool,
    /// Where the caret is in the window, in logical pixels.
    caret: Option<Area>,
    /// Where a finger was let go just now.
    last_touch: Option<Point>,
    /// The keys that are held now, for clicks.
    held: Held,
    modifiers: Modifiers,
    /// The ones that were held when the user did what the app's code hasn't seen yet.
    acted_with: Option<Modifiers>,
    /// What the app wants to give the keyboard to.
    wants_focus: Option<Id>,
    /// The parts of long lists that the app's code described.
    stretches: Vec<Stretch>,
    primitives: Vec<Primitive>,
    viewport: Option<Viewport>,
    /// The same as the system has it, without the zoom.
    unzoomed: Option<Viewport>,
    /// How much larger the app wants everything in the window.
    zoom: f32,
    wake_after: Option<Duration>,
    reads_hover: bool,
    watched: Watched,
    clock: Clock,
    stale: bool,
    warned: HashSet<String>,
    /// What controls remember by themselves, such as whether part of a tree is open.
    memory: FastMap<Id, f32>,
    /// How large the last layout made the elements that want to know.
    sizes: FastMap<Id, Size>,
    /// Where in the window the elements are that want to know.
    shown_at: FastMap<Id, Area>,
    /// What the mouse takes from one element to another.
    carry: Option<Carry>,
    /// What the window layer knows the window by.
    window_handle: Option<Rc<dyn Any>>,
    /// Stretches of scrolling content that the app wants to be seen.
    wanted: Vec<(Id, Want)>,
    news: News,
    asks: Asks,
    waker: Waker,
    /// Whether Escape was pressed last, so Tab leads on even where it does something else.
    tab_leaves: bool,
    /// The control of the app's own that shows letters which the keyboard may still change.
    composes: Option<Id>,
    /// Whether scrolling goes on after the frame that is being made.
    is_scrolling: bool,
    /// Whether the window fills the whole screen, as far as the window system says.
    full_screen: bool,
    /// Whether it is as large as the screen allows, with its title bar.
    maximized: bool,
    /// What tells this window from the others.
    own: Id,
    /// The windows that this one opened.
    windows: Children,
    screens: Rc<[Screen]>,
    /// The screen that the window is on, and where on it in logical pixels.
    screen: Option<Screen>,
    position: Option<Point>,
    /// Whether the app gave this window another theme than the place it was opened at.
    has_own_theme: bool,
    /// Whether nothing is drawn behind everything.
    is_clear: bool,
    /// Whether that can't work here, so the window has a background after all.
    hides_behind: bool,
    /// Whether the app's code ran since the last frame of this window.
    was_described: bool,
    /// Whether it ran since somebody asked when it wants to run again.
    has_run: bool,
    /// Whether the window needs a frame, whatever is in it.
    wants_frame: bool,
    /// What was behind everything in the last frame.
    shown_background: Color,
}

/// More waiting clicks than this in one frame are dropped, so broken hardware can't hang the app.
const MOST_PASSES: usize = 32;

/// Code that depends on sizes can change them again. After this many tries, that has to do.
const MOST_LAYOUTS: usize = 8;

/// Longer gaps count as this many seconds, so nothing jumps when a window wakes up.
const LONGEST_STEP: f32 = 0.1;

/// The WCAG minimum for normal text.
const READABLE_CONTRAST: f32 = 4.5;

impl Engine {
    /// Starts with nothing on screen.
    pub fn new(theme: Theme) -> Self {
        Self {
            theme: Rc::new(theme),
            tree: Tree::default(),
            input: Input::default(),
            targets: Vec::new(),
            behind: Vec::new(),
            popups: Popups::default(),
            layers: Vec::new(),
            tips: Tips::NONE,
            solver: Solver::default(),
            boxes: Vec::new(),
            areas: Vec::new(),
            resting: Vec::new(),
            places: Vec::new(),
            text: TextCache::default(),
            motions: FastMap::default(),
            scrolls: Scrolls::default(),
            editors: Editors::default(),
            blink: Blink::START,
            active: true,
            caret: None,
            last_touch: None,
            held: Held::default(),
            modifiers: Modifiers::NONE,
            acted_with: None,
            wants_focus: None,
            stretches: Vec::new(),
            primitives: Vec::new(),
            viewport: None,
            unzoomed: None,
            zoom: 1.0,
            wake_after: None,
            reads_hover: false,
            watched: Watched::default(),
            clock: Clock::default(),
            stale: true,
            warned: HashSet::new(),
            memory: FastMap::default(),
            sizes: FastMap::default(),
            shown_at: FastMap::default(),
            carry: None,
            window_handle: None,
            wanted: Vec::new(),
            news: News::default(),
            asks: Asks::default(),
            waker: Waker::default(),
            tab_leaves: false,
            composes: None,
            is_scrolling: false,
            full_screen: false,
            maximized: false,
            own: Id::ROOT,
            windows: Children::default(),
            screens: Rc::default(),
            screen: None,
            position: None,
            has_own_theme: false,
            is_clear: false,
            hides_behind: false,
            was_described: false,
            has_run: false,
            wants_frame: false,
            shown_background: CLEAR,
        }
    }

    /// Changes the theme of the whole window.
    pub fn set_theme(&mut self, theme: Theme) {
        if *self.theme != theme {
            self.theme = Rc::new(theme);
            self.stale = true;
        }
    }

    /// Says that fonts were added outside the view, so all text has to be measured again.
    pub fn fonts_changed(&mut self) {
        self.text.clear();
        self.stale = true;
    }

    /// Says whether the user wants less movement. Everything then jumps to where it belongs.
    pub fn set_calm(&mut self, calm: bool) {
        if self.clock.is_calm != calm {
            self.clock.is_calm = calm;
            self.stale = true;
        }
    }

    /// Sets what wakes the window when something changes on another thread.
    pub fn set_waker(&mut self, waker: Waker) {
        self.waker = waker;
    }

    /// Sets what an app gets that asks for the window itself.
    pub fn set_window_handle(&mut self, handle: Option<Rc<dyn Any>>) {
        self.window_handle = handle;
        self.stale = true;
    }

    /// Says whether the window fills the whole screen.
    pub fn set_full_screen(&mut self, full: bool) {
        if self.full_screen != full {
            self.full_screen = full;
            self.note_news(true);
        }
    }

    /// Says whether the window is as large as the screen allows.
    pub fn set_maximized(&mut self, maximized: bool) {
        if self.maximized != maximized {
            self.maximized = maximized;
            self.note_news(true);
        }
    }

    /// Says whether the window has the keyboard.
    pub fn set_active(&mut self, active: bool) {
        if self.active != active {
            self.active = active;
            self.note_news(self.watched.focus);
        }
    }

    /// Tells whether what is behind the window would show, if the app asks for that.
    pub fn set_shows_behind(&mut self, shows: bool) {
        if self.hides_behind == shows {
            self.hides_behind = !shows;
            self.note_news(self.is_clear);
        }
    }

    /**
        Lets the app's code run for something new about the window, if it asks for that. It runs
        twice, because what comes first in it may depend on what it finds out later.
    */
    fn note_news(&mut self, is_asked_for: bool) {
        self.stale |= is_asked_for;
        self.news.about_window |= is_asked_for;
    }

    /// Whether what is behind the window shows where nothing is drawn.
    fn is_see_through(&self) -> bool {
        self.is_clear && !self.hides_behind
    }

    /// Makes the next frame run the app's code, even if nothing else calls for it.
    pub fn refresh(&mut self) {
        self.stale = true;
    }

    /// Takes in something the user did. Returns whether a new frame is needed to show it.
    pub fn handle(&mut self, event: Event) -> bool {
        let before = self.input.position(Pointer::Mouse);
        let waited = self.waiting_tip();
        let had_tip = self.tip_with(&event);
        let moved = matches!(event, Event::Moved(Pointer::Mouse, _));
        let changed = self.react(event);
        if self.input.has_news() {
            self.acted_with = Some(self.modifiers);
        }
        if moved {
            self.follow_mouse(before);
        }
        // The mouse may have come to something that has words, or left it.
        self.tip_with(&Event::Returned) || changed || had_tip || self.waiting_tip() != waited
    }

    fn react(&mut self, event: Event) -> bool {
        if let Event::MenuAsked { by_mouse } = event {
            return self.ask_for_menu(by_mouse);
        }
        if let Event::Activate(id) = event
            && self.activate_row(id)
        {
            return true;
        }
        let (told, rest) = self.tell_with(event);
        let Some(event) = rest else {
            return told;
        };
        let (carried, rest) = self.carry_with(event);
        let Some(event) = rest else {
            return carried;
        };
        let (closed, rest) = self.popup_with(event);
        let Some(event) = rest else {
            return closed;
        };
        let (typed, rest) = self.type_with(event);
        let Some(event) = rest else {
            return typed;
        };
        if let Event::Key {
            key, down: true, ..
        } = event
            && self.input.rove(key, &self.targets)
        {
            self.stale = true;
            self.follow_focus();
            return true;
        }
        let (edited, rest) = self.edit_with(event);
        let Some(event) = rest else {
            return edited;
        };
        if let Event::Scrolled { distance, .. } = &event
            && let Some(id) = self.watching(&self.watched.wheel)
        {
            self.input.scroll_on(id, *distance);
            self.stale = true;
            return true;
        }
        let (scrolled, rest) = self.scroll_with(event);
        let Some(event) = rest else {
            return scrolled;
        };
        if self.grab_window(&event) {
            return closed || carried || scrolled;
        }
        let activity = matches!(event, Event::Blurred | Event::Returned);
        if activity {
            self.set_active(event == Event::Returned);
            self.blink = Blink::START;
        }
        match event {
            Event::Held(held) => self.held = held,
            Event::Blurred => {
                self.held = Held::default();
                self.hold(Modifiers::NONE);
            }
            Event::Down(_) => self.tab_leaves = false,
            Event::Up(pointer) => self.last_touch = self.input.position(pointer),
            _ => {}
        }
        let by_keyboard = match &event {
            Event::Focus(_) => true,
            Event::Key { key, down, .. } => *key == Key::Tab && *down,
            _ => false,
        };
        let field = self.writes_in();
        let Changes {
            interaction,
            appearance,
            tapped,
        } = self.input.handle(event.clone(), &self.targets);
        let followed_mouse = matches!(event, Event::Moved(Pointer::Mouse, _))
            && self.watching(&self.watched.pointer).is_some();
        self.stale |= interaction || followed_mouse || (appearance && self.reads_hover);
        let refocused = self.change_field(field, by_keyboard);
        self.point_with(&event, tapped);
        let followed = by_keyboard && self.follow_focus();
        closed
            || carried
            || scrolled
            || followed
            || followed_mouse
            || interaction
            || appearance
            || refocused
            || activity
    }

    /// Notes which keys are held. Returns whether the app's code wants to know.
    fn hold(&mut self, modifiers: Modifiers) -> bool {
        let differs = std::mem::replace(&mut self.modifiers, modifiers) != modifiers;
        let is_news = differs && self.watched.modifiers;
        self.note_news(is_news);
        is_news
    }

    /// Clicks one row of something that is clicked as a whole. Returns whether it was one.
    fn activate_row(&mut self, id: Id) -> bool {
        let nodes = &self.tree.nodes;
        let Some(index) = nodes.iter().position(|node| node.id == id) else {
            return false;
        };
        let rows = std::iter::successors(nodes[index].parent, |&index| nodes[index].parent)
            .find(|&index| nodes[index].element.sense == Sense::Rows);
        let Some(rows) = rows else { return false };
        let middle = self.areas[index].center();
        let corner = self.areas[rows];
        let at = Point::new(middle.x - corner.x, middle.y - corner.y);
        self.input.click_at(nodes[rows].id, at);
        self.stale = true;
        true
    }

    /// The element under the mouse, if it is among those that watch for something.
    fn watching(&self, watched: &[Id]) -> Option<Id> {
        self.input
            .hovered(&self.targets)
            .filter(|id| watched.contains(id))
    }

    /// What the mouse should look like now.
    pub fn cursor(&self) -> Cursor {
        if self.carry.is_some() {
            return Cursor::Grabbing;
        }
        let under = self.input.hovered(&self.targets);
        let target = self.targets.iter().find(|target| Some(target.id) == under);
        target.map_or(Cursor::Arrow, |target| self.cursor_of(target))
    }

    /// Where the caret is in the window, in logical pixels, if the user is in a text field.
    pub fn caret(&self) -> Option<Area> {
        self.caret
    }

    /**
        Makes a frame. The app's code only runs when something it depends on has changed. Hover
        effects and other movement are drawn from what it described last.
    */
    pub fn frame(
        &mut self,
        view: &mut View,
        text: &mut dyn TextEngine,
        viewport: Viewport,
        elapsed: Duration,
    ) -> Frame<'_> {
        self.prepare_and_run(WindowKey::MAIN, view, text, viewport, elapsed);
        self.finish_frame(text, elapsed)
    }

    /**
        Makes a frame of any window, as [`Engine::frame`] does. The app's code describes all of
        them at once, so the others may need a frame after it: see [`Engine::take_changed`].
        There is none if the window is gone, which can happen while the app's code runs.
    */
    pub fn frame_in(
        &mut self,
        window: WindowKey,
        view: &mut View,
        text: &mut dyn TextEngine,
        viewport: Viewport,
        elapsed: Duration,
    ) -> Option<Frame<'_>> {
        self.prepare_and_run(window, view, text, viewport, elapsed);
        let window = self.at_mut(window)?;
        Some(window.finish_frame(text, elapsed))
    }

    /// Runs the app's code if it has to, without a frame, as when no window can be seen.
    pub fn update(&mut self, view: &mut View, text: &mut dyn TextEngine) {
        if self.is_stale() {
            self.renew_all(view, text);
        }
    }

    fn prepare_and_run(
        &mut self,
        window: WindowKey,
        view: &mut View,
        text: &mut dyn TextEngine,
        viewport: Viewport,
        elapsed: Duration,
    ) {
        let Some(own) = self.at_mut(window) else {
            return;
        };
        own.unzoomed = Some(viewport);
        let viewport = viewport.zoomed(own.zoom);
        own.advance_time(viewport, elapsed);
        let has_scrolled = !own.stale && own.scrolls.take_moved();
        if has_scrolled {
            own.find_targets(viewport);
            own.settle_popups();
            own.stale |= own.settle_carry() | own.note_places();
        }
        if self.is_stale() {
            self.renew_all(view, text);
        }
    }

    /// Lets time pass for what moves by itself, and notes whether that calls for the app's code.
    fn advance_time(&mut self, viewport: Viewport, elapsed: Duration) {
        self.text.begin_frame(viewport.scale);
        let seconds = elapsed.as_secs_f32();
        self.is_scrolling = self.advance_scrolls(seconds);
        // Whoever wants every frame gets it, however the frame came about.
        self.stale |= self.clock.runs_on;
        self.clock.untold = seconds.min(LONGEST_STEP);
        if !self.clock.is_calm {
            self.clock.now += f64::from(self.clock.untold);
        }
        self.stale |= self.viewport != Some(viewport) || self.is_past_a_stretch();
        self.viewport = Some(viewport);
    }

    /// Moves everything on and paints it.
    fn finish_frame(&mut self, text: &mut dyn TextEngine, elapsed: Duration) -> Frame<'_> {
        let seconds = elapsed.as_secs_f32();
        let duration = if self.clock.is_calm {
            0.0
        } else {
            self.theme.motion
        };
        let scrolling = std::mem::take(&mut self.is_scrolling);
        let moving = self.advance(seconds) | scrolling | self.tips.advance(seconds, duration);
        let viewport = self.viewport.expect("every frame starts with its viewport");
        self.paint(text, viewport);
        self.was_described = false;
        self.wants_frame = false;
        self.shown_background = self.background();
        let is_moving = |primitive: &Primitive| primitive.drawing.is_moving();
        let shades = !self.clock.is_calm && self.primitives.iter().any(is_moving);
        let tip = self.waiting_tip();
        Frame {
            primitives: &self.primitives,
            scale: viewport.scale,
            background: self.background(),
            moving,
            running: shades || self.clock.runs_on,
            wake_after: self.wake_after,
            blink_after: self.caret.and_then(|_| self.blink.next()),
            tip,
        }
    }

    /// What is behind everything in the window.
    fn background(&self) -> Color {
        if self.is_see_through() {
            CLEAR
        } else {
            self.theme.background
        }
    }

    /**
        When the app's code wants to run again if nothing happens before, counted from now. There
        is only an answer if the code has run since the last call.
    */
    pub fn take_wake(&mut self) -> Option<Option<Duration>> {
        if !std::mem::take(&mut self.has_run) {
            return None;
        }
        let mut soonest = None;
        self.everywhere(&mut |window| {
            soonest = soonest.into_iter().chain(window.wake_after).min();
            false
        });
        Some(soonest)
    }

    /// Runs the app's code until every window is up to date.
    fn renew_all(&mut self, view: &mut View, text: &mut dyn TextEngine) {
        self.renew(view, text);
        if self.everywhere(&mut Self::give_focus) {
            // The code that asked who has the keyboard saw the old answer.
            self.renew(view, text);
            self.everywhere(&mut |window| window.wants_focus.take().is_some());
        }
        if self.everywhere(&mut |window| window.settle_carry() | window.note_places()) {
            self.renew(view, text);
        }
    }

    /// Runs the app's code and works out where everything goes.
    fn renew(&mut self, view: &mut View, text: &mut dyn TextEngine) {
        self.everywhere(&mut |window| std::mem::take(&mut window.stale));
        self.describe(view, text);
        self.arrange_all(text);
        /*
            The new layout may show another part of a list than the old one did, or give something
            another size than its code counted on.
        */
        for _ in 0..MOST_LAYOUTS {
            if !self.everywhere(&mut |window| window.is_past_a_stretch() | window.note_sizes()) {
                break;
            }
            self.describe(view, text);
            self.arrange_all(text);
        }
        self.everywhere(&mut |window| {
            window.scrolls.forget_missing();
            window.editors.forget_missing();
            if let Some(viewport) = window.viewport {
                window.find_targets(viewport);
                window.settle_popups();
            }
            false
        });
    }

    fn arrange_all(&mut self, text: &mut dyn TextEngine) {
        self.everywhere(&mut |window| {
            if let Some(viewport) = window.viewport {
                window.arrange(text, viewport);
            }
            false
        });
    }

    /// Gives the keyboard to what the app asked for. Returns whether it was somewhere else.
    fn give_focus(&mut self) -> bool {
        let Some(id) = self.wants_focus.take() else {
            return false;
        };
        let is_there = self.targets.iter().any(|target| target.id == id);
        if !is_there || self.input.focus() == Some(id) {
            return false;
        }
        let field = self.writes_in();
        self.input.focus_on(id, self.input.shows_focus());
        self.change_field(field, true);
        self.follow_focus();
        true
    }

    /// Describes the window to a screen reader, in physical pixels.
    pub fn semantics(&self) -> Vec<SemanticNode> {
        let scale = self.viewport.map_or(1.0, |viewport| viewport.scale);
        let scaled = |area: Area| {
            Area::new(
                area.x * scale,
                area.y * scale,
                area.width * scale,
                area.height * scale,
            )
        };
        let describe = |((node, area), place): ((&Node, &Area), &Place)| SemanticNode {
            id: node.id,
            parent: node.parent.map(|parent| self.tree.nodes[parent].id),
            role: node.element.role,
            label: node.element.label.clone(),
            area: scaled(place.transform.bounds(*area)),
            value: node.element.value,
            text: match &node.element.field {
                Some(field) => Some(field.text.clone()),
                None => node.element.text.clone(),
            },
            expanded: node.element.expanded,
            secret: node
                .element
                .field
                .as_ref()
                .is_some_and(|field| field.secret),
            on: node.element.on,
            selection: match &node.element.field {
                Some(field) => field.selection(),
                None => node.element.selection,
            },
            tip: node.element.tip.clone(),
            disabled: node.element.disabled,
            interactive: !matches!(node.element.sense, Sense::Nothing | Sense::Window)
                && !node.element.disabled,
        };
        self.tree
            .nodes
            .iter()
            .zip(&self.areas)
            .zip(&self.resting)
            .map(describe)
            .collect()
    }

    /// The element that has the keyboard.
    pub fn focus(&self) -> Option<Id> {
        self.input.focus()
    }

    /// Runs the app's code until every click is handled and the values on screen are fresh.
    fn describe(&mut self, view: &mut View, text: &mut dyn TextEngine) {
        let mut is_done = false;
        for _ in 0..MOST_PASSES {
            // The app may have asked for another zoom in between.
            let Some(viewport) = self.viewport else {
                return;
            };
            self.run_view(view, text, viewport);
            is_done = !self.finish_pass();
            if is_done {
                break;
            }
        }
        if let Some(viewport) = self.viewport.filter(|_| !is_done) {
            self.everywhere(&mut |window| {
                while window.input.finish_interactions() {}
                false
            });
            self.run_view(view, text, viewport);
            self.finish_pass();
        }
        self.close_forgotten();
        if self.everywhere(&mut |window| std::mem::take(&mut window.windows.fonts_added)) {
            self.everywhere(&mut |window| {
                window.text.clear();
                false
            });
        }
    }

    /// Lets a close button of the app's own do what the system's does. Returns whether that is news.
    fn hear_close(&mut self) -> bool {
        std::mem::take(&mut self.asks.close_asked) && {
            self.tell_with(Event::CloseAsked);
            self.watched.closing
        }
    }

    /// Uses the theme that the app has just asked for. Returns whether it is another one.
    fn take_theme(&mut self) -> bool {
        let Some(theme) = self.asks.theme.take() else {
            return false;
        };
        let differs = *self.theme != theme;
        self.has_own_theme = true;
        self.set_theme(theme);
        differs
    }

    /// Uses the zoom that the app has just asked for. Returns whether it is another one.
    fn take_zoom(&mut self) -> bool {
        let Some(zoom) = self.asks.zoom.take().filter(|zoom| *zoom != self.zoom) else {
            return false;
        };
        self.zoom = zoom;
        self.viewport = self.unzoomed.map(|viewport| viewport.zoomed(zoom));
        if let Some(viewport) = self.viewport {
            self.text.begin_frame(viewport.scale);
        }
        self.wants_frame = true;
        true
    }

    /// How much larger the app wants everything in the window.
    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    fn run_view(&mut self, view: &mut View, engine: &mut dyn TextEngine, viewport: Viewport) {
        self.tree.clear();
        self.wake_after = None;
        self.reads_hover = false;
        self.watched.clear();
        self.clock.runs_on = false;
        self.stretches.clear();
        self.windows.begin();
        self.was_described = true;
        self.has_run = true;
        self.viewport = Some(viewport);
        let mut builder = Builder {
            tree: &mut self.tree,
            input: &self.input,
            modifiers: self.acted_with.unwrap_or(self.modifiers),
            wants_focus: &mut self.wants_focus,
            targets: &self.targets,
            behind: &self.behind,
            popups: &mut self.popups,
            within: Vec::new(),
            memory: &mut self.memory,
            sizes: &self.sizes,
            places: &self.shown_at,
            carry: &mut self.carry,
            window_handle: self.window_handle.as_ref(),
            wanted: &mut self.wanted,
            news: &self.news,
            asks: &mut self.asks,
            waker: &self.waker,
            full_screen: self.full_screen,
            maximized: self.maximized,
            see_through: self.is_clear && !self.hides_behind,
            wake_after: &mut self.wake_after,
            reads_hover: &mut self.reads_hover,
            watched: &mut self.watched,
            scrolls: &self.scrolls,
            stretches: &mut self.stretches,
            editors: &mut self.editors,
            text: &mut self.text,
            engine,
            theme: self.theme.clone(),
            window: viewport.size,
            scale: viewport.scale,
            zoom: self.zoom,
            is_active: self.active,
            own: self.own,
            windows: &mut self.windows,
            screens: &self.screens,
            screen: self.screen.as_ref(),
            position: self.position,
            next_key: None,
            one_line: false,
            clock: &mut self.clock,
        };
        builder.nest(window_element(&self.theme, viewport.covered), |builder| {
            view(builder)
        });
        builder.clock.untold = 0.0;
        if cfg!(debug_assertions) {
            for (name, role) in builder.unnamed() {
                let warning =
                    format!("a {name} has no label, so a screen reader only says {role:?}");
                warn_once(&mut self.warned, warning);
            }
        }
        let nodes = &self.tree.nodes;
        self.popups
            .forget_missing(|owner| nodes.iter().any(|node| node.id == owner));
        self.tree.raise_popups();
    }

    /// Notes how large the layout made what wants to know. Returns whether that is news.
    fn note_sizes(&mut self) -> bool {
        let mut sizes = FastMap::default();
        for id in &self.watched.sizes {
            if let Some(index) = self.tree.nodes.iter().position(|node| node.id == *id) {
                sizes.insert(*id, self.areas[index].size());
            }
        }
        let is_news = sizes != self.sizes;
        self.sizes = sizes;
        is_news
    }

    /// Notes where in the window things are that want to know. Returns whether that is news.
    fn note_places(&mut self) -> bool {
        let mut shown_at = FastMap::default();
        for id in &self.watched.places {
            if let Some(index) = self.tree.nodes.iter().position(|node| node.id == *id) {
                let area = self.resting[index].transform.bounds(self.areas[index]);
                shown_at.insert(*id, area);
            }
        }
        let is_news = shown_at != self.shown_at;
        self.shown_at = shown_at;
        is_news
    }

    fn arrange(&mut self, engine: &mut dyn TextEngine, viewport: Viewport) {
        let Self {
            tree,
            text,
            solver,
            boxes,
            areas,
            scrolls,
            editors,
            wanted,
            ..
        } = self;
        for node in &mut tree.nodes {
            node.gutter = gutter(node, text, engine);
        }
        boxes.clear();
        boxes.extend(tree.nodes.iter().map(Node::layout_box));
        let mut measure = |index: usize, width: Option<f32>| {
            let node = &tree.nodes[index];
            if let Some(field) = node.element.field.as_ref().filter(|field| field.many_lines) {
                let spec = node.field_spec(field);
                let room = width.unwrap_or(f32::MAX);
                let page = text.page(engine, &spec, field.longest_row(room));
                return Size::new(page.width().min(room), page.height());
            }
            if node.element.rich.is_some() {
                let most = width.filter(|_| !node.element.one_line).unwrap_or(f32::MAX);
                let page = text.page(engine, &node.text_spec(), Some(most));
                // Rounded up, or a box as wide as its text could wrap it by accident.
                let whole = |length: f32| (length * viewport.scale).ceil() / viewport.scale;
                let room = width.unwrap_or(f32::MAX);
                return Size::new(whole(page.width()).min(room), whole(page.height()));
            }
            if node.element.one_line {
                let size = text.shape(engine, &node.text_spec(), None).size;
                return Size::new(size.width.min(width.unwrap_or(f32::MAX)), size.height);
            }
            text.shape(engine, &node.text_spec(), width).size
        };
        let solved = solver.solve(boxes, viewport.size, &mut measure);
        areas.clear();
        areas.extend(solved.iter().map(|area| snap(*area, viewport.scale)));

        for index in 0..tree.nodes.len() {
            if let Some((part, around)) = tree.nodes[index].part_of() {
                let node = &tree.nodes[around];
                let inside = areas[around].inset(node.padding());
                let spec = node.text_spec();
                let (part, width) = if node.element.one_line {
                    let pixel = 1.0 / viewport.scale;
                    let shown = text.fitting(engine, &spec, inside.width, pixel);
                    let shown = shown.unwrap_or(spec.text.len());
                    (part.start.min(shown)..part.end.min(shown), f32::MAX)
                } else {
                    (part, inside.width)
                };
                let page = text.page(engine, &spec, Some(width));
                let stretches = page.stretches(&part);
                areas[index] = tree.nodes[index].lie_on(&stretches, inside);
                continue;
            }
            let padding = tree.nodes[index].padding();
            let page = tree.nodes[index].element.field.as_ref().and_then(|field| {
                if !field.many_lines {
                    return None;
                }
                let width = areas[index].inset(padding).width;
                let spec = tree.nodes[index].field_spec(field);
                Some((
                    text.page(engine, &spec, field.longest_row(width)),
                    field.caret,
                ))
            });
            if let Some((page, _)) = &page
                && let Some(scrolling) = &mut tree.nodes[index].element.scrolling
            {
                scrolling.text_length = page.height();
            }
            let node = &tree.nodes[index];
            if let Some(scrolling) = &node.element.scrolling {
                let mut room = scrolling::room(tree, areas, index, scrolling);
                let across = across_of(node.id);
                if let Some((page, _)) = page.as_ref().filter(|_| node.has_long_lines()) {
                    let room_across = scrolling::room_across(node, areas[index], page.width());
                    if room_across.most > 0.0 {
                        room.corner = HANDLE_CORNER;
                    }
                    scrolls.update(across, room_across);
                }
                scrolls.update(node.id, room);
                let mut follows = editors.take_follows(node.id);
                for (_, want) in wanted.extract_if(.., |(id, _)| *id == node.id) {
                    match want {
                        Want::Stretch(from, to) => scrolls.show(node.id, from, to),
                        Want::Place(place) => {
                            scrolls.jump(node.id, scrolling.axis.of(place));
                            scrolls.jump(across, place.x);
                            follows = false;
                        }
                    }
                }
                if let Some((page, caret)) = page.filter(|_| follows) {
                    let caret = page.caret_area(caret);
                    scrolls.show(node.id, caret.y, caret.bottom() + padding.vertical());
                    let before = (caret.x - BEFORE_CARET).max(0.0);
                    scrolls.show(across, before, caret.right() + padding.horizontal());
                }
            }
        }
    }

    /// Works out what can be hit, and where. Popups go to their places on the way.
    fn find_targets(&mut self, viewport: Viewport) {
        /*
            Elements are hit where they rest. If one that shrinks when pressed were hit where it
            is drawn, a press near its edge would push it out from under the mouse.
        */
        self.resting.clear();
        self.targets.clear();
        let mut layer = None;
        for index in 0..self.tree.nodes.len() {
            if let Some(popup) = self.tree.nodes[index].element.popup {
                layer = Some(popup.owner);
                let corner = self.popup_place(index, popup);
                self.move_popup(index, corner, viewport.scale);
            }
            let node = &self.tree.nodes[index];
            let area = self.areas[index];
            let visual = node.element.style.resolve(0.0, 0.0, node.element.disabled);
            let scrolled = scrolling::offset(&self.scrolls, node, viewport.scale);
            let place = Place::of(node, area, &visual, scrolled, &self.resting);
            self.resting.push(place);
            if node.element.sense != Sense::Nothing && !node.element.disabled {
                self.targets.push(Target {
                    id: node.id,
                    area,
                    sense: node.element.sense,
                    types: node.element.types,
                    transform: place.transform,
                    form: node.element.form.clone(),
                    clip: place.clip,
                    node: index,
                    layer,
                    group: self.tree.roving_around(index),
                    on: node.element.on == Some(true),
                });
            }
        }
    }

    /// Moves a popup with everything in it, so that its top left corner is at a place.
    fn move_popup(&mut self, index: usize, corner: Point, scale: f32) {
        let round = |value: f32| (value * scale).round() / scale;
        let now = self.areas[index];
        let (x, y) = (round(corner.x) - now.x, round(corner.y) - now.y);
        if (x, y) == (0.0, 0.0) {
            return;
        }
        let inside = index..self.tree.nodes[index].end;
        for area in &mut self.areas[inside.clone()] {
            *area = area.across(x).down(y);
        }
        for index in inside {
            let node = &self.tree.nodes[index];
            if let Some(scrolling) = &node.element.scrolling {
                let room = scrolling::room(&self.tree, &self.areas, index, scrolling);
                self.scrolls.update(node.id, room);
            }
        }
    }

    /// Moves every spring on. Returns whether any of them still moves.
    fn advance(&mut self, seconds: f32) -> bool {
        let hovered = self.picked().or(self.input.hovered(&self.targets));
        let calm = self.clock.is_calm;
        let mut moving = false;
        let mut kept = FastMap::default();
        kept.reserve(self.motions.len());
        for node in &self.tree.nodes {
            let on = as_amount(node.element.on == Some(true));
            let element = &node.element;
            let is_plain = element.on.is_none() && element.popup.is_none();
            if element.sense == Sense::Nothing && is_plain {
                continue;
            }
            let mut motion = self.motions.get(&node.id).copied().unwrap_or(Motion {
                hover: Spring::resting(0.0),
                press: Spring::resting(0.0),
                on: Spring::resting(on),
                opened: Spring::resting(0.0),
            });
            motion.hover.aim(as_amount(hovered == Some(node.id)));
            motion
                .press
                .aim(as_amount(self.input.is_pressed(node.id, &self.targets)));
            motion.on.aim(on);
            motion.opened.aim(as_amount(element.popup.is_some()));
            for spring in [
                &mut motion.hover,
                &mut motion.press,
                &mut motion.on,
                &mut motion.opened,
            ] {
                if spring.is_moving() {
                    let duration = if calm { 0.0 } else { node.theme.motion };
                    spring.advance(seconds, duration);
                    moving |= spring.is_moving();
                }
            }
            kept.insert(node.id, motion);
        }
        self.motions = kept;
        moving
    }

    fn paint(&mut self, engine: &mut dyn TextEngine, viewport: Viewport) {
        let tip = self.shown_tip();
        let carried = self.carried_node();
        let picked = self.picked();
        let Self {
            tree,
            areas,
            places,
            primitives,
            text,
            motions,
            input,
            targets,
            warned,
            scrolls,
            editors,
            blink,
            active,
            caret,
            clock,
            tips,
            ..
        } = self;
        *caret = None;
        primitives.clear();
        places.clear();
        let window = Clip {
            area: Area::new(0.0, 0.0, viewport.size.width, viewport.size.height),
            radius: 0.0,
            transform: STILL,
        };
        let mut brush = Brush {
            list: primitives,
            cache: text,
            engine,
            pixel: 1.0 / viewport.scale,
            time: clock.now as f32,
        };
        let hovered = picked.or(input.hovered(targets));
        let ringed = input.visible_focus().filter(|_| picked.is_none());
        // Scrolling elements whose content is being drawn. Their handles go on top of it.
        let mut open: Vec<usize> = Vec::new();
        for (index, (node, &area)) in tree.nodes.iter().zip(areas.iter()).enumerate() {
            while let Some(&around) = open.last()
                && tree.nodes[around].end <= index
            {
                open.pop();
                let mut paint = brush.painter(&tree.nodes[around], &places[around], window);
                scrolling::draw_handles(scrolls, &tree.nodes[around], &mut paint);
            }
            let element = &node.element;
            if element.scrolling.is_some() {
                open.push(index);
            }
            let motion = motions.get(&node.id);
            let amount = |spring: fn(&Motion) -> &Spring| motion.map_or(0.0, |m| spring(m).value());
            let (hover_amount, press_amount) = (amount(|m| &m.hover), amount(|m| &m.press));
            let mut visual = element
                .style
                .resolve(hover_amount, press_amount, element.disabled);
            if element.popup.is_some() {
                visual.opacity *= amount(|m| &m.opened);
            }
            if cfg!(debug_assertions)
                && let Some(warning) = unreadable(element, &visual)
            {
                warn_once(warned, warning);
            }
            let focused = input.focus() == Some(node.id);
            let padding = node.padding();
            let scrolled = scrolling::offset(scrolls, node, viewport.scale);
            let place = Place::of(node, area, &visual, scrolled, places);
            if element.selected.is_some() {
                let start = Point::new(padding.left, padding.top);
                let width = if element.one_line {
                    f32::MAX
                } else {
                    area.inset(padding).width
                };
                editors.place_page(node.id, &node.text_spec(), start, width);
            }
            let field = element.field.as_ref().map(|shown| {
                let inside = area.inset(padding);
                let edited = focused && *active && !element.disabled;
                let (font, spec) = (node.text_spec(), node.field_spec(shown));
                let start = Point::new(inside.x - area.x, inside.y - area.y);
                let mut stands = None;
                let width = shown.longest_row(inside.width);
                if focused {
                    let page = brush.cache.page(brush.engine, &spec, width);
                    stands = Some((page.caret_area(shown.caret), page.width()));
                }
                let moved = if let Some(width) = width {
                    let start = Point::new(start.x - scrolled.x, start.y - scrolled.y);
                    editors.place_page(node.id, &font, start, width);
                    scrolled
                } else {
                    let stands = stands.map(|(caret, length)| (caret.x, length));
                    let moved = editors.place(node.id, &font, start, inside.width, stands);
                    Point::new(moved, 0.0)
                };
                if let Some((stands, _)) = stands.filter(|_| edited) {
                    let bar = Area {
                        x: inside.x + stands.x - moved.x,
                        y: inside.y + stands.y - moved.y,
                        width: CARET_WIDTH,
                        height: if shown.many_lines {
                            stands.height
                        } else {
                            inside.height
                        },
                    };
                    *caret = Some(place.transform.bounds(bar));
                }
                Field {
                    shown,
                    moved,
                    edited,
                    caret_shows: edited && blink.shows,
                    highlighter: element.highlighter.as_ref(),
                }
            });
            let typed_into = element.types && focused && *active && !element.disabled;
            if typed_into {
                let at = element.caret.map_or(area, |at| Area {
                    x: area.x + at.x,
                    y: area.y + at.y,
                    ..at
                });
                *caret = Some(place.transform.bounds(at));
            }
            let state = State {
                area,
                padding,
                label: &element.label,
                caret_shows: typed_into && blink.shows,
                hovered: hovered == Some(node.id),
                pressed: input.is_pressed(node.id, targets),
                // A text field always shows where typing goes, however the user got there.
                focused: ringed == Some(node.id) || (focused && field.is_some()),
                field,
                disabled: element.disabled,
                on: element.on == Some(true),
                value: element.value,
                hover_amount,
                press_amount,
                on_amount: amount(|m| &m.on),
                style: &visual,
                theme: &node.theme,
            };
            let spill = element.spill.unwrap_or_else(|| element.look.spill(&state));
            places.push(place);
            if place.hides(area.grow(spill), window.area) {
                continue;
            }
            let spilled = Clip {
                area: area.grow(spill),
                radius: 0.0,
                transform: place.transform,
            };
            let mut painter = brush.painter(node, &place, window);
            if place.clip.is_none() {
                // One cut has to do, and one that was asked for matters more than this one. What is
                // outside the window can't show anyway, and cutting there would lose round corners.
                painter.clip = spilled;
            }
            painter.own = own_label(node, focused && *active);
            painter.part = element.part.as_ref();
            let behind = Behind::of(&element.style, hover_amount, press_amount, element.disabled);
            painter.blend = behind.blend;
            painter.glass = Some((&visual, behind.blur));
            element.look.draw(&mut painter, &state);
            if state.focused && !element.look.draws_focus() && element.sense != Sense::Read {
                painter.clip = place.clip.unwrap_or(window);
                match &element.form {
                    Some(form) => {
                        let form = form.clone().moved(area.x, area.y);
                        // Two quiet edges keep the ring visible on a shape of its own color.
                        painter.stroke(&form, FOCUS_RING_WIDTH * 3.0, state.theme.background);
                        painter.stroke(&form, FOCUS_RING_WIDTH, state.theme.accent);
                    }
                    None => draw_focus_ring(&mut painter, &state),
                }
            }
        }
        while let Some(around) = open.pop() {
            let mut paint = brush.painter(&tree.nodes[around], &places[around], window);
            scrolling::draw_handles(scrolls, &tree.nodes[around], &mut paint);
        }
        if let Some(index) = tip {
            let at = places[index].transform.bounds(areas[index]);
            tips.paint(&mut brush, &tree.nodes[index], at, viewport);
        }
        if let Some((index, mouse)) = carried {
            carry::paint(&mut brush, &tree.nodes[index], mouse, viewport);
        }
    }
}

/// What every painter of a frame shares.
struct Brush<'a> {
    list: &'a mut Vec<Primitive>,
    cache: &'a mut TextCache,
    engine: &'a mut dyn TextEngine,
    pixel: f32,
    time: f32,
}

impl Brush<'_> {
    /// A painter for one element, which may draw wherever the elements around it let it.
    fn painter(&mut self, node: &Node, place: &Place, window: Clip) -> Painter<'_> {
        Painter {
            list: self.list,
            cache: self.cache,
            engine: self.engine,
            font: TextSpec {
                pieces: Rc::default(),
                ..node.text_spec()
            },
            own: None,
            part: None,
            clip: place.clip.unwrap_or(window),
            opacity: place.opacity,
            blend: Blend::Normal,
            glass: None,
            transform: place.transform,
            pixel: self.pixel,
            time: self.time,
        }
    }
}

/// What the label of an element has that other words in it don't, if it has anything like that.
fn own_label(node: &Node, active: bool) -> Option<Own> {
    let element = &node.element;
    let selected = element.selected.clone().filter(|_| active);
    let selected = selected.unwrap_or_default();
    (element.rich.is_some() || !selected.is_empty()).then(|| Own {
        label: element.label.clone(),
        rich: element.rich.clone(),
        selected,
        selection: node.theme.accent.alpha(SELECTION_OPACITY),
    })
}

const FOCUS_RING_GAP: f32 = 2.0;
const FOCUS_RING_WIDTH: f32 = 2.0;

/// Draws around an element, or just inside it where the ring would be cut off.
fn draw_focus_ring(painter: &mut Painter, state: &State) {
    let outside = FOCUS_RING_GAP + FOCUS_RING_WIDTH;
    let cut = painter.clip.transform.bounds(painter.clip.area);
    let ring = painter.transform.bounds(state.area.grow(outside));
    let distance = if cut.intersect(ring) == ring {
        outside
    } else {
        0.0
    };
    painter.outline(
        state.area.grow(distance),
        state.style.radius + distance,
        FOCUS_RING_WIDTH,
        state.theme.accent,
    );
}

/// The space around everything in the window, as a multiple of the theme's spacing.
pub(crate) const WINDOW_MARGIN: f32 = 3.0;

/// The outermost element, which fills the window.
fn window_element(theme: &Theme, covered: Insets) -> Element {
    let edge = theme.spacing * WINDOW_MARGIN;
    let layout = BoxLayout {
        gap: theme.spacing * 1.5,
        padding: Insets {
            left: edge + covered.left,
            right: edge + covered.right,
            top: edge + covered.top,
            bottom: edge + covered.bottom,
        },
        align: Align::Start,
        ..BoxLayout::default()
    };
    Element {
        layout,
        ..Element::new("window", Role::Group, "")
    }
}

/// Moves edges to whole physical pixels, so straight lines stay sharp.
fn snap(area: Area, scale: f32) -> Area {
    let round = |value: f32| (value * scale).round() / scale;
    let corner = Point::new(round(area.x), round(area.y));
    Area::new(
        corner.x,
        corner.y,
        round(area.right()) - corner.x,
        round(area.bottom()) - corner.y,
    )
}

fn as_amount(flag: bool) -> f32 {
    if flag { 1.0 } else { 0.0 }
}

/// Only a solid background can be judged. Behind anything see-through could be any color.
fn unreadable(element: &Element, visual: &Visual) -> Option<String> {
    let behind = visual.fill.solid()?;
    let judged = element.fits_label
        && !element.disabled
        && behind.opacity == 1.0
        && visual.text.opacity == 1.0;
    let contrast = behind.contrast(visual.text);
    (judged && contrast < READABLE_CONTRAST).then(|| {
        format!(
            "the text of {} \"{}\" is hard to read: \
             its contrast is {contrast:.1} and should be at least {READABLE_CONTRAST}",
            element.name, element.label
        )
    })
}

fn warn_once(warned: &mut HashSet<String>, warning: String) {
    if !warned.contains(&warning) {
        eprintln!("kroma: {warning}");
        warned.insert(warning);
    }
}

/// How much of a line shows before the caret when a text scrolls back across to it.
const BEFORE_CARET: f32 = 60.0;

/// Room is kept for this many digits, so a short text doesn't move when it gets its tenth line.
const FEWEST_DIGITS: usize = 2;

/// How much room the numbers of a text's lines take, if they show.
fn gutter(node: &Node, text: &mut TextCache, engine: &mut dyn TextEngine) -> f32 {
    let Some(field) = node.element.field.as_ref().filter(|field| field.numbers) else {
        return 0.0;
    };
    let breaks = field.text.bytes().filter(|&byte| byte == b'\n').count();
    let digits = (breaks + 1).ilog10() as usize + 1;
    let widest = TextSpec {
        text: "0".repeat(digits.max(FEWEST_DIGITS)).into(),
        ..node.text_spec()
    };
    text.shape(engine, &widest, None).size.width + widest.size * NUMBER_GAP
}

#[cfg(test)]
mod tests;
