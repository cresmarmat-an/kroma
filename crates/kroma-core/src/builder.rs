//! What controls are built with. Kroma's own controls use nothing else.

use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::time::Duration;

use crate::edit::{Editors, Shown};
use crate::element::{Element, Tree};
use crate::geometry::{Area, Point, Size};
use crate::hash::FastHasher;
use crate::id::Id;
use crate::input::{Input, Interaction, Pointer, Sense, Target};
use crate::layout::BoxLayout;
use crate::look::Look;
use crate::path::Path;
use crate::scroll::{Scrolling, Scrolls};
use crate::semantics::{Role, Value};
use crate::style::Style;
use crate::text::{FontError, TextCache, TextEngine, TextSpec};
use crate::theme::Theme;

/// Describes the elements of one frame, from top to bottom.
pub struct Builder<'a> {
    pub(crate) tree: &'a mut Tree,
    pub(crate) input: &'a Input,
    pub(crate) targets: &'a [Target],
    pub(crate) wake_after: &'a mut Option<Duration>,
    pub(crate) reads_hover: &'a mut bool,
    pub(crate) watched: &'a mut Watched,
    pub(crate) scrolls: &'a Scrolls,
    pub(crate) stretches: &'a mut Vec<Stretch>,
    pub(crate) editors: &'a mut Editors,
    pub(crate) text: &'a mut TextCache,
    pub(crate) engine: &'a mut dyn TextEngine,
    pub(crate) theme: Rc<Theme>,
    pub(crate) window: Size,
    pub(crate) next_key: Option<u64>,
    pub(crate) clock: &'a mut Clock,
}

/// The time an app's code can go by.
#[derive(Default)]
pub(crate) struct Clock {
    /// Seconds since the app started, without the time in which nothing moved.
    pub now: f64,
    /// Seconds since the last frame, or none when the code runs again for the same one.
    pub untold: f32,
    /// Whether the code wants to run again for the next frame.
    pub runs_on: bool,
    /// Whether the user would rather see less movement.
    pub is_calm: bool,
}

/// Elements that ask for more than clicks and drags.
#[derive(Default)]
pub(crate) struct Watched {
    /// They want to know where on them the mouse is.
    pub pointer: Vec<Id>,
    /// They use the wheel themselves.
    pub wheel: Vec<Id>,
}

impl Watched {
    pub fn clear(&mut self) {
        self.pointer.clear();
        self.wheel.clear();
    }
}

/// The part of a long list that was described. Scrolling past it calls for more.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Stretch {
    pub id: Id,
    pub from: f32,
    pub to: f32,
}

/// Points at an element of the frame that is being described.
#[derive(Clone, Copy, Debug)]
pub struct ElementRef(usize);

impl Builder<'_> {
    /// The theme at this place.
    pub fn theme(&self) -> &Rc<Theme> {
        &self.theme
    }

    /// The size of the window in logical pixels.
    pub fn window(&self) -> Size {
        self.window
    }

    /// Adds a font from the bytes of its file, and gives the family names it brought.
    pub fn add_font(&mut self, file: Vec<u8>) -> Result<Vec<String>, FontError> {
        let names = self.engine.add_font(file)?;
        self.text.clear();
        Ok(names)
    }

    /// The names of all font families that can be used, in alphabetical order.
    pub fn font_names(&mut self) -> Rc<[String]> {
        self.engine.font_names()
    }

    /// Uses another theme for everything `content` describes.
    pub fn with_theme(&mut self, theme: Rc<Theme>, content: impl FnOnce(&mut Self)) {
        let outside = std::mem::replace(&mut self.theme, theme);
        content(self);
        self.theme = outside;
    }

    /**
        Gives the next element a name of its own. An item in a list keeps its focus and movement
        when the list is sorted only if it has a key.
    */
    pub fn key(&mut self, key: impl Hash) {
        let mut hasher = FastHasher::default();
        key.hash(&mut hasher);
        self.next_key = Some(hasher.finish());
    }

    /// Asks for another frame after some time, even if the user does nothing.
    pub fn wake_after(&mut self, delay: Duration) {
        let sooner = self.wake_after.map_or(delay, |planned| planned.min(delay));
        *self.wake_after = Some(sooner);
    }

    /**
        Asks for another frame right after this one, and says how many seconds have passed since
        the last. The first answer after a rest is short, because nothing was moving before it.
    */
    pub fn animate(&mut self) -> f32 {
        self.clock.runs_on = true;
        self.clock.untold
    }

    /// Whether the user turned movement off in their system.
    pub fn is_calm(&self) -> bool {
        self.clock.is_calm
    }

    /// Adds an element with nothing inside.
    pub fn add(&mut self, element: Element) -> ElementRef {
        self.nest(element, |_| ())
    }

    /// Adds an element with others inside.
    pub fn nest(&mut self, mut element: Element, content: impl FnOnce(&mut Self)) -> ElementRef {
        element.style = self.theme.style_of(element.name).over(element.style);
        let index = self
            .tree
            .open(element, self.next_key.take(), self.theme.clone());
        content(self);
        self.tree.close();
        ElementRef(index)
    }

    /// Puts a style on top of the one an element has.
    pub fn restyle(&mut self, element: ElementRef, style: Style) {
        let own = &mut self.tree.nodes[element.0].element.style;
        *own = style.over(std::mem::take(own));
    }

    /// Replaces how an element is drawn.
    pub fn redraw_with(&mut self, element: ElementRef, look: Rc<dyn Look>) {
        self.tree.nodes[element.0].element.look = look;
    }

    /// Sets how far outside its area an element may draw, in logical pixels.
    pub fn set_spill(&mut self, element: ElementRef, distance: f32) {
        self.tree.nodes[element.0].element.spill = Some(distance);
    }

    /// Makes only a part of an element react to the user, measured from its top left corner.
    pub fn set_form(&mut self, element: ElementRef, form: Path) {
        self.tree.nodes[element.0].element.form = Some(form);
    }

    /// Cuts off what is inside an element at its edge.
    pub fn set_clips(&mut self, element: ElementRef, clips: bool) {
        self.tree.nodes[element.0].element.clips = clips;
    }

    /// Lets an element scroll what is inside it.
    pub fn set_scrolling(&mut self, element: ElementRef, scrolling: Scrolling) {
        self.tree.nodes[element.0].element.scrolling = Some(scrolling);
    }

    /// Changes how an element scrolls, if it does.
    pub fn change_scrolling(&mut self, element: ElementRef, change: impl FnOnce(&mut Scrolling)) {
        if let Some(scrolling) = &mut self.tree.nodes[element.0].element.scrolling {
            change(scrolling);
        }
    }

    /**
        For a long list inside the scrolling element that is open now: the part that has to be
        described, from its start to its end in logical pixels. The rest can be left out until
        the user scrolls there.
    */
    pub fn visible_stretch(&mut self) -> (f32, f32) {
        let id = self.tree.open_id();
        let length = self.scrolls.visible_length(id, self.window);
        let position = self.scrolls.position(id);
        // Half a view more on both sides, so slow scrolling rarely runs the app's code.
        let spare = length / 2.0;
        let stretch = Stretch {
            id,
            from: position - spare,
            to: position + length + spare,
        };
        self.stretches.push(stretch);
        (stretch.from, stretch.to)
    }

    /// Changes an element's sizes and alignment.
    pub fn relayout(&mut self, element: ElementRef, change: impl FnOnce(&mut BoxLayout)) {
        change(&mut self.tree.nodes[element.0].element.layout);
    }

    /// Changes whether an element can be used.
    pub fn set_disabled(&mut self, element: ElementRef, disabled: bool) {
        self.tree.nodes[element.0].element.disabled = disabled;
    }

    /// What the user did to an element since the last frame. A disabled one reports nothing.
    pub fn interaction(&self, element: ElementRef) -> Interaction {
        let node = &self.tree.nodes[element.0];
        if node.element.disabled {
            Interaction::default()
        } else {
            self.input.interaction(node.id)
        }
    }

    /// Whether the mouse is over an element.
    pub fn is_hovered(&mut self, element: ElementRef) -> bool {
        *self.reads_hover = true;
        self.input.hovered(self.targets) == Some(self.id(element))
    }

    /// Whether an element is held down.
    pub fn is_pressed(&mut self, element: ElementRef) -> bool {
        *self.reads_hover = true;
        self.input.is_pressed(self.id(element), self.targets)
    }

    /**
        Does what the user did in a text field, and shows the text. The element needs a
        [`Element::field`], whose hint and secret stay as they are.
    */
    pub fn edit(&mut self, element: ElementRef, text: &mut String) {
        let node = &mut self.tree.nodes[element.0];
        let font = node.text_spec();
        let Some(field) = &mut node.element.field else {
            return;
        };
        let (cache, engine) = (&mut *self.text, &mut *self.engine);
        let mut measure = |spec: &TextSpec| cache.line(engine, spec);
        let (outcome, shown) = self
            .editors
            .work(node.id, text, field.secret, font, &mut measure);
        let hint = std::mem::take(&mut field.hint);
        *field = Shown { hint, ..shown };
        node.element.changed = outcome.changed;
        node.element.submitted = outcome.submitted;
    }

    /// Sets what an empty text field says about what belongs in it.
    pub fn set_hint(&mut self, element: ElementRef, hint: &str) {
        if let Some(field) = &mut self.tree.nodes[element.0].element.field {
            field.hint = hint.into();
        }
    }

    /// Whether an element has the keyboard.
    pub fn is_focused(&self, element: ElementRef) -> bool {
        self.input.focus() == Some(self.id(element))
    }

    /// Notes that the user has just changed what an element stands for.
    pub fn set_changed(&mut self, element: ElementRef, changed: bool) {
        self.tree.nodes[element.0].element.changed = changed;
    }

    /// Whether the user has just changed what an element stands for.
    pub fn is_changed(&self, element: ElementRef) -> bool {
        self.tree.nodes[element.0].element.changed
    }

    /// Whether the user has just pressed Enter in a text field.
    pub fn is_submitted(&self, element: ElementRef) -> bool {
        self.tree.nodes[element.0].element.submitted
    }

    /// Where a pointer holds an element down, from the element's top left corner.
    pub fn held_at(&mut self, element: ElementRef) -> Option<Point> {
        *self.reads_hover = true;
        let id = self.id(element);
        self.on_element(id, self.input.holding(id)?)
    }

    /// Where the mouse is over an element, from the element's top left corner.
    pub fn hovered_at(&mut self, element: ElementRef) -> Option<Point> {
        let id = self.id(element);
        self.watched.pointer.push(id);
        if !self.is_hovered(element) {
            return None;
        }
        self.on_element(id, self.input.position(Pointer::Mouse)?)
    }

    /**
        How far the wheel or a touchpad scrolled over an element since the last frame, in logical
        pixels. Down is positive. Nothing around the element scrolls then.
    */
    pub fn scrolled(&mut self, element: ElementRef) -> f32 {
        self.watched.wheel.push(self.id(element));
        self.interaction(element).scrolled
    }

    /// Turns a place in the window into one on an element.
    fn on_element(&self, id: Id, position: Point) -> Option<Point> {
        let target = self.targets.iter().find(|target| target.id == id)?;
        let point = target.transform.undo(position);
        Some(Point::new(point.x - target.area.x, point.y - target.area.y))
    }

    /// Changes what an element reacts to.
    pub fn set_sense(&mut self, element: ElementRef, sense: Sense) {
        self.tree.nodes[element.0].element.sense = sense;
    }

    /// Sets the number an element reports to screen readers and to its look.
    pub fn set_value(&mut self, element: ElementRef, value: Value) {
        self.tree.nodes[element.0].element.value = Some(value);
    }

    /// Sets whether an element that can be on or off is on.
    pub fn set_on(&mut self, element: ElementRef, on: bool) {
        self.tree.nodes[element.0].element.on = Some(on);
    }

    /// An element's lasting identity.
    pub fn id(&self, element: ElementRef) -> Id {
        self.tree.nodes[element.0].id
    }

    /// Where the last frame drew an element that reacts to the user.
    pub fn last_area(&self, element: ElementRef) -> Option<Area> {
        let id = self.id(element);
        self.targets
            .iter()
            .find(|target| target.id == id)
            .map(|target| target.area)
    }

    /// Whether an element is missing a name that a screen reader user needs.
    pub(crate) fn unnamed(&self) -> impl Iterator<Item = (&'static str, Role)> {
        self.tree
            .nodes
            .iter()
            .map(|node| &node.element)
            .filter_map(|element| {
                let missing = element.role.needs_label() && element.label.trim().is_empty();
                missing.then_some((element.name, element.role))
            })
    }
}
