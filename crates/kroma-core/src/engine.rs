//! Runs the app's code, works out the frame and remembers what has to last until the next one.

mod editing;
mod place;
mod scrolling;

use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use crate::builder::{Builder, Clock, Stretch, Watched};
use crate::color::Color;
use crate::edit::Editors;
use crate::element::{Element, Node, Tree};
use crate::geometry::{Area, Insets, Point, Size};
use crate::hash::FastMap;
use crate::id::Id;
use crate::input::{Changes, Event, Held, Input, Key, Pointer, Sense, Target};
use crate::layout::{Align, BoxLayout, LayoutBox, Solver};
use crate::look::{Field, State};
use crate::motion::Spring;
use crate::paint::{CARET_WIDTH, Clip, Painter, Primitive};
use crate::scroll::Scrolls;
use crate::semantics::{Role, SemanticNode};
use crate::style::Visual;
use crate::text::{TextCache, TextEngine, TextSpec};
use crate::theme::Theme;
use crate::transform::STILL;
use editing::Blink;
use place::Place;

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

/// A finished frame.
pub struct Frame<'a> {
    /// What to draw, from back to front.
    pub primitives: &'a [Primitive],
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
}

/// What the mouse should look like where it is.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Cursor {
    /// The usual arrow.
    #[default]
    Arrow,
    /// The upright bar that goes between letters.
    Text,
}

/// Smooth values of one element.
#[derive(Clone, Copy)]
struct Motion {
    hover: Spring,
    press: Spring,
    on: Spring,
}

/// Code that describes the window.
pub type View<'a> = dyn FnMut(&mut Builder) + 'a;

/// One window's worth of elements, input and movement. It knows no window system and no GPU.
pub struct Engine {
    theme: Rc<Theme>,
    tree: Tree,
    input: Input,
    targets: Vec<Target>,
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
    /// The parts of long lists that the app's code described.
    stretches: Vec<Stretch>,
    primitives: Vec<Primitive>,
    viewport: Option<Viewport>,
    wake_after: Option<Duration>,
    reads_hover: bool,
    watched: Watched,
    clock: Clock,
    stale: bool,
    warned: HashSet<String>,
}

/// More waiting clicks than this in one frame are dropped, so broken hardware can't hang the app.
const MOST_PASSES: usize = 32;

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
            stretches: Vec::new(),
            primitives: Vec::new(),
            viewport: None,
            wake_after: None,
            reads_hover: false,
            watched: Watched::default(),
            clock: Clock::default(),
            stale: true,
            warned: HashSet::new(),
        }
    }

    /// Changes the theme of the whole window.
    pub fn set_theme(&mut self, theme: Theme) {
        if *self.theme != theme {
            self.theme = Rc::new(theme);
            self.stale = true;
        }
    }

    /// Says whether the user wants less movement. Everything then jumps to where it belongs.
    pub fn set_calm(&mut self, calm: bool) {
        if self.clock.is_calm != calm {
            self.clock.is_calm = calm;
            self.stale = true;
        }
    }

    /// Makes the next frame run the app's code, even if nothing else calls for it.
    pub fn refresh(&mut self) {
        self.stale = true;
    }

    /// Takes in something the user did. Returns whether a new frame is needed to show it.
    pub fn handle(&mut self, event: Event) -> bool {
        let (edited, rest) = self.edit_with(event);
        let Some(event) = rest else {
            return edited;
        };
        if let Event::Scrolled { distance, .. } = &event
            && let Some(id) = self.watching(&self.watched.wheel)
        {
            self.input.scroll_on(id, distance.y);
            self.stale = true;
            return true;
        }
        let (scrolled, rest) = self.scroll_with(event);
        let Some(event) = rest else {
            return scrolled;
        };
        let activity = matches!(event, Event::Blurred | Event::Returned);
        if activity {
            self.active = event == Event::Returned;
            self.blink = Blink::START;
        }
        match event {
            Event::Held(held) => self.held = held,
            Event::Blurred => self.held = Held::default(),
            Event::Up(pointer) => self.last_touch = self.input.position(pointer),
            _ => {}
        }
        let by_keyboard = match &event {
            Event::Focus(_) => true,
            Event::Key { key, down, .. } => *key == Key::Tab && *down,
            _ => false,
        };
        let field = self.focused_field();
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
        scrolled || followed || followed_mouse || interaction || appearance || refocused || activity
    }

    /// The element under the mouse, if it is among those that watch for something.
    fn watching(&self, watched: &[Id]) -> Option<Id> {
        self.input
            .hovered(&self.targets)
            .filter(|id| watched.contains(id))
    }

    /// What the mouse should look like now.
    pub fn cursor(&self) -> Cursor {
        let under = self.input.hovered(&self.targets);
        let target = self.targets.iter().find(|target| Some(target.id) == under);
        match target {
            Some(target) if target.sense == Sense::Edit => Cursor::Text,
            _ => Cursor::Arrow,
        }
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
        self.text.begin_frame(viewport.scale);
        let seconds = elapsed.as_secs_f32();
        let scrolling = self.advance_scrolls(seconds);
        // Whoever wants every frame gets it, however the frame came about.
        self.stale |= self.clock.runs_on;
        self.clock.untold = seconds.min(LONGEST_STEP);
        if !self.clock.is_calm {
            self.clock.now += f64::from(self.clock.untold);
        }
        self.stale |= self.viewport != Some(viewport) || self.is_past_a_stretch();
        if self.stale {
            self.viewport = Some(viewport);
            self.stale = false;
            self.describe(view, text, viewport);
            self.arrange(text, viewport);
            // The new layout may show another part of a list than the old one did.
            if self.is_past_a_stretch() {
                self.describe(view, text, viewport);
                self.arrange(text, viewport);
            }
            self.scrolls.forget_missing();
            self.editors.forget_missing();
            self.find_targets(viewport);
            // What was under the mouse may have moved away from it.
            self.input.forget_missing(&self.targets);
        } else if self.scrolls.take_moved() {
            self.find_targets(viewport);
        }
        let moving = self.advance(seconds) | scrolling;
        self.paint(text, viewport);
        let is_moving = |primitive: &Primitive| primitive.drawing.is_moving();
        let shades = !self.clock.is_calm && self.primitives.iter().any(is_moving);
        Frame {
            primitives: &self.primitives,
            background: self.theme.background,
            moving,
            running: shades || self.clock.runs_on,
            wake_after: self.wake_after,
            blink_after: self.caret.and_then(|_| self.blink.next()),
        }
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
            text: node.element.field.as_ref().map(|field| field.text.clone()),
            secret: node
                .element
                .field
                .as_ref()
                .is_some_and(|field| field.secret),
            on: node.element.on,
            disabled: node.element.disabled,
            interactive: node.element.sense != Sense::Nothing && !node.element.disabled,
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
    fn describe(&mut self, view: &mut View, text: &mut dyn TextEngine, viewport: Viewport) {
        for _ in 0..MOST_PASSES {
            self.run_view(view, text, viewport);
            // What came before a text field doesn't know yet what the user did in it.
            if !self.input.finish_interactions() & !self.editors.take_acted() {
                return;
            }
        }
        while self.input.finish_interactions() {}
        self.run_view(view, text, viewport);
    }

    fn run_view(&mut self, view: &mut View, engine: &mut dyn TextEngine, viewport: Viewport) {
        self.tree.clear();
        self.wake_after = None;
        self.reads_hover = false;
        self.watched.clear();
        self.clock.runs_on = false;
        self.stretches.clear();
        let mut builder = Builder {
            tree: &mut self.tree,
            input: &self.input,
            targets: &self.targets,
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
            next_key: None,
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
    }

    fn arrange(&mut self, engine: &mut dyn TextEngine, viewport: Viewport) {
        let Self {
            tree,
            text,
            solver,
            boxes,
            areas,
            scrolls,
            ..
        } = self;
        boxes.clear();
        boxes.extend(tree.nodes.iter().map(Node::layout_box));
        let mut measure = |index: usize, width: Option<f32>| {
            let shaped = text.shape(engine, &tree.nodes[index].text_spec(), width);
            shaped.size
        };
        let solved = solver.solve(boxes, viewport.size, &mut measure);
        areas.clear();
        areas.extend(solved.iter().map(|area| snap(*area, viewport.scale)));

        for (index, node) in tree.nodes.iter().enumerate() {
            if let Some(scrolling) = &node.element.scrolling {
                scrolls.update(node.id, scrolling::room(tree, areas, index, scrolling));
            }
        }
    }

    /// Works out what can be hit, and where.
    fn find_targets(&mut self, viewport: Viewport) {
        let Self {
            tree,
            areas,
            resting,
            targets,
            scrolls,
            ..
        } = self;
        /*
            Elements are hit where they rest. If one that shrinks when pressed were hit where it
            is drawn, a press near its edge would push it out from under the mouse.
        */
        resting.clear();
        targets.clear();
        for (node, area) in tree.nodes.iter().zip(areas.iter()) {
            let visual = node.element.style.resolve(0.0, 0.0, node.element.disabled);
            let scrolled = scrolling::offset(scrolls, node, viewport.scale);
            let place = Place::of(node, *area, &visual, scrolled, resting);
            resting.push(place);
            if node.element.sense != Sense::Nothing && !node.element.disabled {
                targets.push(Target {
                    id: node.id,
                    area: *area,
                    sense: node.element.sense,
                    transform: place.transform,
                    form: node.element.form.clone(),
                    clip: place.clip,
                });
            }
        }
    }

    /// Moves every spring on. Returns whether any of them still moves.
    fn advance(&mut self, seconds: f32) -> bool {
        let hovered = self.input.hovered(&self.targets);
        let calm = self.clock.is_calm;
        let mut moving = false;
        let mut kept = FastMap::default();
        kept.reserve(self.motions.len());
        for node in &self.tree.nodes {
            let on = as_amount(node.element.on == Some(true));
            if node.element.sense == Sense::Nothing && node.element.on.is_none() {
                continue;
            }
            let mut motion = self.motions.get(&node.id).copied().unwrap_or(Motion {
                hover: Spring::resting(0.0),
                press: Spring::resting(0.0),
                on: Spring::resting(on),
            });
            motion.hover.aim(as_amount(hovered == Some(node.id)));
            motion
                .press
                .aim(as_amount(self.input.is_pressed(node.id, &self.targets)));
            motion.on.aim(on);
            for spring in [&mut motion.hover, &mut motion.press, &mut motion.on] {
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
        let hovered = input.hovered(targets);
        // Scrolling elements whose content is being drawn. Their handles go on top of it.
        let mut open: Vec<usize> = Vec::new();
        for (index, (node, &area)) in tree.nodes.iter().zip(areas.iter()).enumerate() {
            while let Some(&around) = open.last()
                && tree.nodes[around].end <= index
            {
                open.pop();
                let mut paint = brush.painter(&tree.nodes[around], &places[around], window);
                scrolling::draw_handle(scrolls, &tree.nodes[around], &mut paint);
            }
            let element = &node.element;
            if element.scrolling.is_some() {
                open.push(index);
            }
            let motion = motions.get(&node.id);
            let amount = |spring: fn(&Motion) -> &Spring| motion.map_or(0.0, |m| spring(m).value());
            let (hover_amount, press_amount) = (amount(|m| &m.hover), amount(|m| &m.press));
            let visual = element
                .style
                .resolve(hover_amount, press_amount, element.disabled);
            if cfg!(debug_assertions)
                && let Some(warning) = unreadable(element, &visual)
            {
                warn_once(warned, warning);
            }
            let focused = input.focus() == Some(node.id);
            let padding = element.style.padding.unwrap_or(element.layout.padding);
            let place = Place::of(
                node,
                area,
                &visual,
                scrolling::offset(scrolls, node, viewport.scale),
                places,
            );
            let field = element.field.as_ref().map(|shown| {
                let inside = area.inset(padding);
                let edited = focused && *active && !element.disabled;
                let font = TextSpec {
                    text: shown.text.clone(),
                    ..node.text_spec()
                };
                let mut stands = None;
                if focused {
                    let line = brush.cache.line(brush.engine, &font);
                    stands = Some((line.x(shown.caret), line.width()));
                }
                let moved = editors.place(
                    node.id,
                    &node.text_spec(),
                    inside.x - area.x,
                    inside.width,
                    stands,
                );
                if let Some((x, _)) = stands.filter(|_| edited) {
                    let bar = Area::new(inside.x + x - moved, inside.y, CARET_WIDTH, inside.height);
                    *caret = Some(place.transform.bounds(bar));
                }
                Field {
                    shown,
                    moved,
                    edited,
                    caret_shows: edited && blink.shows,
                }
            });
            let state = State {
                area,
                padding,
                label: &element.label,
                hovered: hovered == Some(node.id),
                pressed: input.is_pressed(node.id, targets),
                // A text field always shows where typing goes, however the user got there.
                focused: input.visible_focus() == Some(node.id) || (focused && field.is_some()),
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
            element.look.draw(&mut painter, &state);
            if state.focused && !element.look.draws_focus() {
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
            scrolling::draw_handle(scrolls, &tree.nodes[around], &mut paint);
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
            font: node.text_spec(),
            clip: place.clip.unwrap_or(window),
            opacity: place.opacity,
            transform: place.transform,
            pixel: self.pixel,
            time: self.time,
        }
    }
}

const FOCUS_RING_GAP: f32 = 2.0;
const FOCUS_RING_WIDTH: f32 = 2.0;

fn draw_focus_ring(painter: &mut Painter, state: &State) {
    let distance = FOCUS_RING_GAP + FOCUS_RING_WIDTH;
    let radius = state.style.radius + distance;
    painter.outline(
        state.area.grow(distance),
        radius,
        FOCUS_RING_WIDTH,
        state.theme.accent,
    );
}

/// The outermost element, which fills the window.
fn window_element(theme: &Theme, covered: Insets) -> Element {
    let edge = theme.spacing * 3.0;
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

#[cfg(test)]
mod tests;
