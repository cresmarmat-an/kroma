//! Runs the app's code, works out the frame and remembers what has to last until the next one.

use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use crate::builder::Builder;
use crate::color::Color;
use crate::element::{Element, Node, Tree};
use crate::geometry::{Area, Insets, Point, Size};
use crate::hash::FastMap;
use crate::id::Id;
use crate::input::{Changes, Event, Input, Sense, Target};
use crate::layout::{Align, BoxLayout, LayoutBox, Solver};
use crate::look::{State, panel_look};
use crate::motion::Spring;
use crate::paint::{Clip, Painter, Primitive};
use crate::semantics::{Role, SemanticNode};
use crate::style::{Style, Visual};
use crate::text::{TextCache, TextEngine};
use crate::theme::Theme;
use crate::transform::{STILL, Transform};

/// The window as the app sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    /// Size in logical pixels.
    pub size: Size,
    /// Physical pixels in one logical pixel.
    pub scale: f32,
}

/// A finished frame.
pub struct Frame<'a> {
    /// What to draw, from back to front.
    pub primitives: &'a [Primitive],
    /// What is behind everything.
    pub background: Color,
    /// Whether something is still moving, so the next frame should follow at once.
    pub moving: bool,
    /// When to make another frame if nothing happens before.
    pub wake_after: Option<Duration>,
}

/// Smooth values of one element.
#[derive(Clone, Copy)]
struct Motion {
    hover: Spring,
    press: Spring,
    on: Spring,
}

/// What an element inherits from the ones around it.
#[derive(Clone, Copy)]
struct Place {
    transform: Transform,
    opacity: f32,
    /// What the element itself may draw in, if something around it cuts it off.
    clip: Option<Clip>,
    /// The same for the elements inside it.
    inner_clip: Option<Clip>,
}

impl Place {
    /// The window itself.
    const OUTSIDE: Self = Self {
        transform: STILL,
        opacity: 1.0,
        clip: None,
        inner_clip: None,
    };

    /// The place of an element with this look, in the element it sits in.
    fn of(node: &Node, area: Area, visual: &Visual, around: &[Self]) -> Self {
        let parent = node.parent.map_or(Self::OUTSIDE, |parent| around[parent]);
        let own = Transform::around(area.center(), visual.scale, visual.turn);
        let transform = own.then(&parent.transform);
        let clip = parent.inner_clip;
        let inner_clip = if node.element.clips {
            let edge = Clip {
                area,
                radius: visual.radius,
                transform,
            };
            Some(clip.map_or(edge, |clip| edge.inside(&clip)))
        } else {
            clip
        };
        Self {
            transform,
            opacity: visual.opacity * parent.opacity,
            clip,
            inner_clip,
        }
    }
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
    primitives: Vec<Primitive>,
    viewport: Option<Viewport>,
    wake_after: Option<Duration>,
    reads_hover: bool,
    stale: bool,
    warned: HashSet<String>,
}

/// More waiting clicks than this in one frame are dropped, so broken hardware can't hang the app.
const MOST_PASSES: usize = 32;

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
            primitives: Vec::new(),
            viewport: None,
            wake_after: None,
            reads_hover: false,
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

    /// Makes the next frame run the app's code, even if nothing else calls for it.
    pub fn refresh(&mut self) {
        self.stale = true;
    }

    /// Takes in something the user did. Returns whether a new frame is needed to show it.
    pub fn handle(&mut self, event: Event) -> bool {
        let Changes {
            interaction,
            appearance,
        } = self.input.handle(event, &self.targets);
        self.stale |= interaction || (appearance && self.reads_hover);
        interaction || appearance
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
        if self.stale || self.viewport != Some(viewport) {
            self.viewport = Some(viewport);
            self.stale = false;
            self.describe(view, viewport);
            self.arrange(text, viewport);
            // What was under the mouse may have moved away from it.
            self.input.forget_missing(&self.targets);
        }
        let moving = self.advance(elapsed.as_secs_f32());
        self.paint(text, viewport);
        Frame {
            primitives: &self.primitives,
            background: self.theme.background,
            moving,
            wake_after: self.wake_after,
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
    fn describe(&mut self, view: &mut View, viewport: Viewport) {
        for _ in 0..MOST_PASSES {
            self.run_view(view, viewport);
            if !self.input.finish_interactions() {
                return;
            }
        }
        while self.input.finish_interactions() {}
        self.run_view(view, viewport);
    }

    fn run_view(&mut self, view: &mut View, viewport: Viewport) {
        self.tree.clear();
        self.wake_after = None;
        self.reads_hover = false;
        let mut builder = Builder {
            tree: &mut self.tree,
            input: &self.input,
            targets: &self.targets,
            wake_after: &mut self.wake_after,
            reads_hover: &mut self.reads_hover,
            theme: self.theme.clone(),
            window: viewport.size,
            next_key: None,
        };
        builder.nest(window_element(&self.theme), |builder| view(builder));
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
            resting,
            targets,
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

        /*
            Elements are hit where they rest. If one that shrinks when pressed were hit where it
            is drawn, a press near its edge would push it out from under the mouse.
        */
        resting.clear();
        targets.clear();
        for (node, area) in tree.nodes.iter().zip(areas.iter()) {
            let visual = node.element.style.resolve(0.0, 0.0, node.element.disabled);
            let place = Place::of(node, *area, &visual, resting);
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
                    spring.advance(seconds, node.theme.motion);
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
            ..
        } = self;
        primitives.clear();
        places.clear();
        let window = Clip {
            area: Area::new(0.0, 0.0, viewport.size.width, viewport.size.height),
            radius: 0.0,
            transform: STILL,
        };
        let hovered = input.hovered(targets);
        for (node, &area) in tree.nodes.iter().zip(areas.iter()) {
            let element = &node.element;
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
            let state = State {
                area,
                padding: element.style.padding.unwrap_or(element.layout.padding),
                label: &element.label,
                hovered: hovered == Some(node.id),
                pressed: input.is_pressed(node.id, targets),
                focused: input.visible_focus() == Some(node.id),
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
            let place = Place::of(node, area, &visual, places);
            places.push(place);
            let spilled = Clip {
                area: area.grow(spill),
                radius: 0.0,
                transform: place.transform,
            };
            let mut painter = Painter {
                list: &mut *primitives,
                cache: &mut *text,
                engine: &mut *engine,
                font: node.text_spec(),
                // One cut has to do, and the one that was asked for matters more.
                clip: place.clip.unwrap_or_else(|| spilled.inside(&window)),
                opacity: place.opacity,
                transform: place.transform,
                pixel: 1.0 / viewport.scale,
            };
            element.look.draw(&mut painter, &state);
            if state.focused && !element.look.draws_focus() {
                painter.clip = place.clip.unwrap_or(window);
                match &element.form {
                    Some(form) => {
                        let form = form.clone().moved(area.x, area.y);
                        painter.stroke(&form, FOCUS_RING_WIDTH, state.theme.accent);
                    }
                    None => draw_focus_ring(&mut painter, &state),
                }
            }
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
fn window_element(theme: &Theme) -> Element {
    let layout = BoxLayout {
        gap: theme.spacing * 1.5,
        padding: Insets::all(theme.spacing * 3.0),
        align: Align::Start,
        ..BoxLayout::default()
    };
    Element {
        name: "window",
        role: Role::Group,
        label: "".into(),
        layout,
        style: Style::new(),
        look: Rc::new(panel_look),
        spill: None,
        form: None,
        clips: false,
        fits_label: false,
        sense: Sense::Nothing,
        value: None,
        on: None,
        disabled: false,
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
