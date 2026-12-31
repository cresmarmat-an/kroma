//! Turns mouse, finger and key events into clicks and drags on elements.

use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use crate::geometry::{Area, Point};
use crate::id::Id;
use crate::image::Image;
use crate::keys::Keys;
use crate::paint::Clip;
use crate::path::Path;
use crate::transform::{STILL, Transform};
use crate::typing::Selection;

/// What moves on the screen. Every finger is its own pointer.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Pointer {
    /// The mouse, or a pen used as one.
    Mouse,
    /// A finger, with the number the system gave it.
    Finger(u64),
}

/// Keys that controls react to.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum Key {
    /// Moves on to the next control.
    Tab,
    /// Clicks at once, or breaks a line.
    Enter,
    /// Clicks when let go. Where text is typed, it comes as a letter.
    Space,
    /// Takes away the letter before the caret.
    Backspace,
    /// Takes away the letter after the caret.
    Delete,
    /// The arrow to the left. On a slider it means less.
    Left,
    /// The arrow to the right. On a slider it means more.
    Right,
    /// The arrow up. On a slider it means more.
    Up,
    /// The arrow down. On a slider it means less.
    Down,
    /// Goes to the start, or the lowest value. On a Mac, Command and the left arrow do it too.
    Home,
    /// Goes to the end, or the highest value. On a Mac, Command and the right arrow do it too.
    End,
    /// One screen back.
    PageUp,
    /// One screen on.
    PageDown,
    /// Closes what is open.
    Escape,
}

/// Keys that change what other keys and clicks mean, while they are held.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Held {
    /// Goes the other way, or selects on the way.
    pub shift: bool,
    /// Goes by words instead of letters. This is Ctrl, or Option on a Mac.
    pub word: bool,
}

/// The keys that are held to give clicks, drags and the wheel another meaning.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[non_exhaustive]
pub struct Modifiers {
    /// Ctrl, or Command on a Mac.
    pub command: bool,
    /// Shift.
    pub shift: bool,
    /// Alt, or Option on a Mac.
    pub alt: bool,
}

impl Modifiers {
    /// None of them.
    pub const NONE: Self = Self {
        command: false,
        shift: false,
        alt: false,
    };
    /// Only Ctrl, or Command on a Mac.
    pub const COMMAND: Self = Self {
        command: true,
        ..Self::NONE
    };
    /// Only Shift.
    pub const SHIFT: Self = Self {
        shift: true,
        ..Self::NONE
    };
    /// Only Alt, or Option on a Mac.
    pub const ALT: Self = Self {
        alt: true,
        ..Self::NONE
    };
}

/// What a key combination asks a text field to do.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum Shortcut {
    /// Selects the whole text.
    SelectAll,
    /// Copies the selection.
    Copy,
    /// Copies the selection and takes it away.
    Cut,
    /// Takes back the last change.
    Undo,
    /// Makes a change again that was taken back.
    Redo,
}

impl Shortcut {
    /// What a letter does while Ctrl is held, or Command on a Mac.
    pub fn for_letter(letter: char, shift: bool) -> Option<Self> {
        match (letter, shift) {
            ('a', _) => Some(Self::SelectAll),
            ('c', _) => Some(Self::Copy),
            ('x', _) => Some(Self::Cut),
            ('z', false) => Some(Self::Undo),
            ('z', true) | ('y', _) => Some(Self::Redo),
            _ => None,
        }
    }
}

/// Something the user or a screen reader did.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Event {
    /// A pointer is at a new place. A finger that touches down sends this first.
    Moved(Pointer, Point),
    /// The main mouse button or a finger went down where the pointer is.
    Down(Pointer),
    /// It went down again in the same place soon after, for the second or third time in a row.
    DownAgain(Pointer, u32),
    /// It was let go.
    Up(Pointer),
    /// The middle mouse button went down where the mouse is.
    MiddleDown,
    /// It was let go.
    MiddleUp,
    /// The pointer left the window, or the system took the touch away.
    Left(Pointer),
    /**
        A wheel or a touchpad scrolled where the mouse is. Down and right are positive, in logical
        pixels. A touchpad is `smooth` by itself, and a wheel comes in steps.
    */
    Scrolled {
        /// How far.
        distance: Point,
        /// Whether to follow it exactly.
        smooth: bool,
    },
    /// The right mouse button was let go, or the key that opens menus was pressed.
    MenuAsked {
        /// Whether it was the mouse, so the menu belongs to what is under it.
        by_mouse: bool,
    },
    /// A key changed.
    Key {
        /// Which one.
        key: Key,
        /// Whether it went down.
        down: bool,
        /// What is held with it.
        held: Held,
    },
    /// A key went down that may be a shortcut of the app. It comes before what else the key means.
    Keys(Keys),
    /// The same keys once more, because the user still holds them.
    KeysAgain(Keys),
    /// The user wants to close the window.
    CloseAsked,
    /// The user dropped a file on the window.
    Dropped(PathBuf),
    /// Other keys are held now than before.
    Held(Held),
    /// The same for an app that gives them a meaning of its own.
    Modifiers(Modifiers),
    /// Letters were typed, or put together from several keys.
    Typed(Rc<str>),
    /**
        Letters that the keyboard may still turn into others, as when writing Chinese, and where
        its own caret is among them. Empty text means that there are none any more.
    */
    Composing(Rc<str>, Option<usize>),
    /// A key combination for the text field that has the keyboard.
    Shortcut(Shortcut),
    /// The user pasted this text.
    Pasted(Rc<str>),
    /// The user pasted this picture.
    PastedImage(Image),
    /// The window lost the keyboard, so held keys and buttons are let go.
    Blurred,
    /// The window has the keyboard again.
    Returned,
    /// A screen reader clicked an element.
    Activate(Id),
    /// A screen reader moved the focus.
    Focus(Id),
    /// A screen reader wants an element to be seen.
    Reveal(Id),
    /// A screen reader set a number.
    SetValue(Id, f32),
    /// A screen reader put in another text.
    SetText(Id, Rc<str>),
    /// A screen reader moved the caret in a text, or selected something.
    Select(Id, Selection),
}

/// What an element reacts to.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Sense {
    /// Nothing. Clicks go to whatever is behind it.
    #[default]
    Nothing,
    /// Clicks, and the keyboard.
    Click,
    /// Dragging, and the arrow keys.
    Drag,
    /**
        Being moved around, by a pointer or by the arrow keys. A press that goes nowhere is a
        click, and so is one by keyboard.
    */
    Move,
    /**
        Clicks that land on one of many rows, and arrow keys that go from row to row. The
        interaction says where on the element the click was.
    */
    Rows,
    /// Selecting words with the mouse, to copy them. Tab goes past it.
    Read,
    /// Typing, and selecting with the mouse and the arrow keys.
    Edit,
    /// The same in a text with many lines, where the arrow keys go up and down too.
    Write,
    /**
        Moving the window, as the system's title bar does. Two clicks make it as large as the
        screen, or put it back. The keyboard never gets there.
    */
    Window,
}

impl Sense {
    /// Whether text can be typed there.
    pub fn edits(self) -> bool {
        matches!(self, Self::Edit | Self::Write)
    }

    /// Whether text can be selected there.
    pub fn selects(self) -> bool {
        self.edits() || self == Self::Read
    }

    /// Whether it stays held when the pointer strays from it.
    fn follows(self) -> bool {
        matches!(self, Self::Drag | Self::Move)
    }
}

/// How the arrow keys go through a group of elements, such as tabs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Roving {
    /// Whether they lie side by side, so left and right lead through them, or below each other.
    pub across: bool,
    /// Whether going to one of them also clicks it.
    pub picks: bool,
}

/// An element that can be hit, where the last frame drew it.
#[derive(Clone, Debug)]
pub(crate) struct Target {
    pub id: Id,
    /// Where it is before it is turned or resized.
    pub area: Area,
    pub sense: Sense,
    /// Whether it takes in typing by itself.
    pub types: bool,
    pub transform: Transform,
    /// The part that reacts, measured from the top left corner of the area.
    pub form: Option<Path>,
    /// What is cut off by something around it can't be hit either.
    pub clip: Option<Clip>,
    /// Where the element is in the tree.
    pub node: usize,
    /// The owner of the popup it is in.
    pub layer: Option<Id>,
    /// The group it is in, if the arrow keys go through that.
    pub group: Option<(Id, Roving)>,
    /// Whether it is on. Tab comes to a group there.
    pub on: bool,
}

impl Target {
    pub fn contains(&self, position: Point) -> bool {
        let point = self.transform.undo(position);
        self.is_visible_at(position)
            && self.area.contains(point)
            && self.form.as_ref().is_none_or(|form| {
                form.contains(Point::new(point.x - self.area.x, point.y - self.area.y))
            })
    }

    /// Whether typing goes there once it has the keyboard.
    fn is_written_in(&self) -> bool {
        self.sense.edits() || self.types
    }

    fn is_visible_at(&self, position: Point) -> bool {
        self.clip
            .is_none_or(|clip| clip.area.contains(clip.transform.undo(position)))
    }

    /// How far away the element's area is, as the user sees it.
    fn distance_to(&self, position: Point) -> f32 {
        self.area.distance_to(self.transform.undo(position)) * self.transform.scale
    }
}

/// What happened to one element since the last frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Interaction {
    /// Clicks, taps and activations by keyboard or screen reader that are still waiting.
    pub clicks: u32,
    /**
        Whether the last click was the second in a row, or Enter was pressed on a row. Something
        to drag hears about it as soon as it is pressed the second time.
    */
    pub double: bool,
    /// Where the last click with a pointer was, from its top left corner.
    pub at: Option<Point>,
    /// How far it was dragged, in logical pixels.
    pub dragged: Point,
    /**
        Where in the window a pointer let go of it, if it is something to drag. A tap can begin
        and end between two frames, and this is all that is left of it then.
    */
    pub let_go_at: Option<Point>,
    /// How far the arrow keys moved it, in logical pixels, if it can be moved.
    pub nudged: Point,
    /**
        How far the wheel or a touchpad scrolled over it, if it asks for that. Down and right are
        positive.
    */
    pub scrolled: Point,
    /// How far it was dragged with the middle mouse button, in logical pixels.
    pub middle_dragged: Point,
    /// Clicks with the middle mouse button.
    pub middle_clicks: u32,
    /// How many steps up, or down when negative, the arrow keys asked for.
    pub steps: f32,
    /// A number the keyboard or a screen reader asked for. Infinite means the end of the range.
    pub set: Option<f32>,
    /// Where in the window the user asked for its menu, with the right mouse button for example.
    pub menu: Option<Point>,
}

/// Fingers are thick. A tap this close to a small control still counts, in logical pixels.
const FINGER_REACH: f32 = 12.0;
/// Below this size a control gets that extra reach. It is the smallest comfortable target.
const COMFORTABLE_TARGET: f32 = 44.0;

/// A hand is never quite still. Something is only moved once the pointer went further than this.
pub(crate) const SHAKE: f32 = 4.0;
/// How far one press of an arrow key moves something, in logical pixels, and with Shift held.
const NUDGE: f32 = 10.0;
const SMALL_NUDGE: f32 = 1.0;
/// The page keys go past this many rows.
const PAGE_OF_ROWS: f32 = 10.0;

#[derive(Clone, Copy, Debug)]
struct Contact {
    position: Point,
    pressed: Option<Id>,
    /// Where it went down, until it leaves that place.
    rests_at: Option<Point>,
    /// How many times in a row it went down there.
    times: u32,
}

impl Contact {
    fn at(position: Point) -> Self {
        Self {
            position,
            pressed: None,
            rests_at: None,
            times: 0,
        }
    }
}

/// What the middle mouse button holds.
#[derive(Clone, Copy, Debug)]
struct Middle {
    id: Id,
    /// Where it went down, until it leaves that place.
    rests_at: Option<Point>,
}

/// Follows every pointer, the keyboard focus and the elements they touch.
#[derive(Default)]
pub(crate) struct Input {
    contacts: HashMap<Pointer, Contact>,
    middle: Option<Middle>,
    interactions: HashMap<Id, Interaction>,
    focus: Option<Id>,
    focus_visible: bool,
    space_held: Option<Id>,
    /// Whether the mouse carries something, so nothing else lights up on the way.
    carrying: bool,
    /// Whether the keyboard took over, so what lies under a mouse that rests doesn't light up.
    mouse_rests: bool,
}

/// What an event means for the next frame.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Changes {
    /// An element was clicked, dragged or stepped, so the app's code has to run.
    pub interaction: bool,
    /// Something only looks different, such as a hovered button.
    pub appearance: bool,
    /// The text field that a finger was let go on.
    pub tapped: Option<Id>,
}

impl Input {
    pub fn handle(&mut self, event: Event, targets: &[Target]) -> Changes {
        let before = self.appearance(targets);
        let mut tapped = None;
        match event {
            Event::Moved(pointer, position) => self.moved(pointer, position, targets),
            Event::Down(pointer) => self.down(pointer, 1, targets),
            Event::DownAgain(pointer, times) => self.down(pointer, times, targets),
            Event::Up(pointer) => tapped = self.up(pointer, targets),
            Event::MiddleDown => {
                self.middle = self.target_at(Pointer::Mouse, targets).map(|id| Middle {
                    id,
                    rests_at: self.position(Pointer::Mouse),
                });
            }
            Event::MiddleUp => self.middle_up(targets),
            Event::Left(pointer) => {
                self.contacts.remove(&pointer);
                if pointer == Pointer::Mouse {
                    self.middle = None;
                }
            }
            Event::Key { key, down, held } => self.key(key, down, held.shift, targets),
            Event::Blurred => {
                self.space_held = None;
                self.middle = None;
                self.contacts
                    .retain(|pointer, _| *pointer == Pointer::Mouse);
                for contact in self.contacts.values_mut() {
                    contact.pressed = None;
                }
            }
            Event::Activate(id) => {
                if targets.iter().any(|target| target.id == id) {
                    self.interact(id).clicks += 1;
                }
            }
            Event::Focus(id) => {
                if targets.iter().any(|target| target.id == id) {
                    self.focus = Some(id);
                    self.focus_visible = true;
                }
            }
            Event::SetValue(id, value) => self.interact(id).set = Some(value),
            // The engine handles scrolling and typing itself.
            Event::Scrolled { .. }
            | Event::MenuAsked { .. }
            | Event::Keys(_)
            | Event::KeysAgain(_)
            | Event::CloseAsked
            | Event::Dropped(_)
            | Event::Reveal(_)
            | Event::Held(_)
            | Event::Modifiers(_)
            | Event::Returned
            | Event::Typed(_)
            | Event::Composing(..)
            | Event::Shortcut(_)
            | Event::Pasted(_)
            | Event::PastedImage(_)
            | Event::SetText(..)
            | Event::Select(..) => {}
        }
        Changes {
            interaction: !self.interactions.is_empty(),
            appearance: before != self.appearance(targets),
            tapped,
        }
    }

    /// Everything that changes how elements look without the app's code running.
    fn appearance(&self, targets: &[Target]) -> (Option<Id>, Vec<Id>, Option<Id>) {
        let mut pressed: Vec<Id> = self
            .contacts
            .iter()
            .filter_map(|(pointer, contact)| {
                contact
                    .pressed
                    .filter(|_| self.is_over_pressed(*pointer, contact, targets))
            })
            .chain(self.space_held)
            .collect();
        pressed.sort_unstable();
        pressed.dedup();
        (self.hovered(targets), pressed, self.visible_focus())
    }

    /// The element under the mouse. Fingers don't hover.
    pub fn hovered(&self, targets: &[Target]) -> Option<Id> {
        if self.mouse_rests || self.carrying {
            return None;
        }
        let contact = self.contacts.get(&Pointer::Mouse)?;
        let under = hit(Pointer::Mouse, contact.position, targets).map(|target| target.id);
        // While something is held, nothing else lights up on the way.
        match contact.pressed {
            Some(pressed) => under.filter(|under| *under == pressed),
            None => under,
        }
    }

    pub fn is_pressed(&self, id: Id, targets: &[Target]) -> bool {
        self.space_held == Some(id)
            || self.contacts.iter().any(|(pointer, contact)| {
                contact.pressed == Some(id) && self.is_over_pressed(*pointer, contact, targets)
            })
    }

    /// The focused element, if the user is moving around with the keyboard.
    pub fn visible_focus(&self) -> Option<Id> {
        self.focus.filter(|_| self.focus_visible)
    }

    pub fn focus(&self) -> Option<Id> {
        self.focus
    }

    /// Whether the user moves around with the keyboard.
    pub fn shows_focus(&self) -> bool {
        self.focus_visible
    }

    /// Hides where the keyboard is, because the user took the mouse.
    pub fn hide_focus(&mut self) {
        self.focus_visible = false;
    }

    pub fn focus_on(&mut self, id: Id, visible: bool) {
        self.focus = Some(id);
        self.focus_visible = visible;
    }

    pub fn forget_focus(&mut self) {
        self.focus = None;
    }

    /// Ignores the mouse until it moves again.
    pub fn rest_mouse(&mut self) {
        self.mouse_rests = true;
    }

    /// Says whether the mouse carries something from one place to another.
    pub fn set_carrying(&mut self, carrying: bool) {
        self.carrying = carrying;
    }

    /// What a pointer holds down, and where it went down, unless it has moved something since.
    pub fn pressed_at(&self, pointer: Pointer) -> Option<(Id, Point)> {
        let contact = self.contacts.get(&pointer)?;
        contact.pressed.zip(contact.rests_at)
    }

    /// Clicks something without a pointer.
    pub fn click(&mut self, id: Id) {
        self.interact(id).clicks += 1;
    }

    /// Clicks a point of something, measured from its top left corner.
    pub fn click_at(&mut self, id: Id, at: Point) {
        let interaction = self.interact(id);
        interaction.clicks += 1;
        interaction.at = Some(at);
    }

    pub fn ask_menu(&mut self, id: Id, at: Point) {
        self.interact(id).menu = Some(at);
    }

    /// What a pointer is on.
    pub fn target_at(&self, pointer: Pointer, targets: &[Target]) -> Option<Id> {
        let position = self.position(pointer)?;
        hit(pointer, position, targets).map(|target| target.id)
    }

    /// Where a pointer is, if it is in the window.
    pub fn position(&self, pointer: Pointer) -> Option<Point> {
        self.contacts.get(&pointer).map(|contact| contact.position)
    }

    /// Whether any pointer holds something down.
    pub fn is_holding(&self) -> bool {
        self.middle.is_some()
            || self
                .contacts
                .values()
                .any(|contact| contact.pressed.is_some())
    }

    /// The element that a pointer holds down.
    pub fn held(&self, pointer: Pointer) -> Option<Id> {
        self.contacts.get(&pointer)?.pressed
    }

    /// Where the pointer is that holds an element down.
    pub fn holding(&self, id: Id) -> Option<Point> {
        let mut contacts = self.contacts.values();
        contacts
            .find(|contact| contact.pressed == Some(id))
            .map(|contact| contact.position)
    }

    /// Whether a pointer holds something that is meant to be dragged.
    pub fn drags(&self, pointer: Pointer, targets: &[Target]) -> bool {
        let pressed = self
            .contacts
            .get(&pointer)
            .and_then(|contact| contact.pressed);
        targets
            .iter()
            .any(|target| Some(target.id) == pressed && target.sense.follows())
    }

    /// Makes a pointer press nothing any more, without a click.
    pub fn let_go(&mut self, pointer: Pointer) {
        if let Some(contact) = self.contacts.get_mut(&pointer) {
            contact.pressed = None;
        }
    }

    /// Whether the focused element does something with a key.
    pub fn uses_key(&self, key: Key, targets: &[Target]) -> bool {
        let sense = targets
            .iter()
            .find(|target| Some(target.id) == self.focus)
            .map_or(Sense::Nothing, |target| target.sense);
        match key {
            Key::Tab => true,
            Key::Enter | Key::Space => !matches!(sense, Sense::Nothing | Sense::Drag | Sense::Read),
            Key::Left | Key::Right => matches!(sense, Sense::Drag | Sense::Move) || sense.edits(),
            Key::Home | Key::End => {
                matches!(sense, Sense::Drag | Sense::Move | Sense::Rows) || sense.edits()
            }
            Key::Up | Key::Down => sense.follows() || matches!(sense, Sense::Rows | Sense::Write),
            Key::Backspace | Key::Delete => sense.edits(),
            Key::PageUp | Key::PageDown => sense == Sense::Rows,
            Key::Escape => false,
        }
    }

    pub fn interaction(&self, id: Id) -> Interaction {
        self.interactions.get(&id).copied().unwrap_or_default()
    }

    /**
        Forgets what the app's code has just seen, and says whether there was anything. Two fast
        clicks between frames are handed over one at a time, so neither gets lost.
    */
    pub fn finish_interactions(&mut self) -> bool {
        let any = !self.interactions.is_empty();
        self.interactions.retain(|_, interaction| {
            let clicks = interaction.clicks.saturating_sub(1);
            *interaction = Interaction {
                clicks,
                ..Interaction::default()
            };
            clicks > 0
        });
        any
    }

    /// Lets go of elements that are no longer on screen.
    pub fn forget_missing(&mut self, targets: &[Target]) {
        let exists = |id: &Id| targets.iter().any(|target| target.id == *id);
        self.focus = self.focus.filter(exists);
        self.space_held = self.space_held.filter(exists);
        self.middle = self.middle.filter(|middle| exists(&middle.id));
        for contact in self.contacts.values_mut() {
            contact.pressed = contact.pressed.filter(exists);
        }
    }

    /// Hands scrolling to an element that uses it for something of its own.
    pub fn scroll_on(&mut self, id: Id, distance: Point) {
        let scrolled = &mut self.interact(id).scrolled;
        scrolled.x += distance.x;
        scrolled.y += distance.y;
    }

    /// Whether the user did something that the app's code hasn't seen yet.
    pub fn has_news(&self) -> bool {
        !self.interactions.is_empty()
    }

    fn interact(&mut self, id: Id) -> &mut Interaction {
        self.interactions.entry(id).or_default()
    }

    fn is_over_pressed(&self, pointer: Pointer, contact: &Contact, targets: &[Target]) -> bool {
        let Some(target) = targets
            .iter()
            .find(|target| Some(target.id) == contact.pressed)
        else {
            return false;
        };
        // A slider stays held when the pointer strays. A button lets go, as buttons always have.
        target.sense.follows() || reaches(pointer, contact.position, target)
    }

    fn moved(&mut self, pointer: Pointer, position: Point, targets: &[Target]) {
        let was_at = self.position(pointer);
        self.mouse_rests &= pointer != Pointer::Mouse || was_at == Some(position);
        if let Some(before) = was_at.filter(|_| pointer == Pointer::Mouse) {
            self.pull_middle(before, position, targets);
        }
        let contact = self
            .contacts
            .entry(pointer)
            .or_insert(Contact::at(position));
        let mut before = std::mem::replace(&mut contact.position, position);
        let Some(id) = contact.pressed.filter(|_| before != position) else {
            return;
        };
        let target = targets.iter().find(|target| target.id == id);
        if target.is_some_and(|target| target.sense == Sense::Move)
            && let Some(start) = contact.rests_at
        {
            if !is_far(start, position) {
                return;
            }
            // What was held back until now isn't lost.
            contact.rests_at = None;
            before = start;
        }
        // On a turned slider, along the slider is what counts.
        let transform = target.map_or(STILL, |target| target.transform);
        let (from, to) = (transform.undo(before), transform.undo(position));
        let dragged = &mut self.interact(id).dragged;
        dragged.x += to.x - from.x;
        dragged.y += to.y - from.y;
    }

    /// Drags what the middle mouse button holds.
    fn pull_middle(&mut self, mut before: Point, position: Point, targets: &[Target]) {
        let Some(middle) = self.middle.as_mut().filter(|_| before != position) else {
            return;
        };
        if let Some(start) = middle.rests_at {
            if !is_far(start, position) {
                return;
            }
            middle.rests_at = None;
            before = start;
        }
        let id = middle.id;
        let target = targets.iter().find(|target| target.id == id);
        let transform = target.map_or(STILL, |target| target.transform);
        let (from, to) = (transform.undo(before), transform.undo(position));
        let dragged = &mut self.interact(id).middle_dragged;
        dragged.x += to.x - from.x;
        dragged.y += to.y - from.y;
    }

    fn middle_up(&mut self, targets: &[Target]) {
        let Some(middle) = self.middle.take() else {
            return;
        };
        let is_on_it = self.target_at(Pointer::Mouse, targets) == Some(middle.id);
        if is_on_it && middle.rests_at.is_some() {
            self.interact(middle.id).middle_clicks += 1;
        }
    }

    fn down(&mut self, pointer: Pointer, times: u32, targets: &[Target]) {
        let Some(contact) = self.contacts.get_mut(&pointer) else {
            return;
        };
        let target = hit(pointer, contact.position, targets);
        // The window system takes over from here, and what has the keyboard keeps it.
        if target.is_some_and(|target| target.sense == Sense::Window) {
            return;
        }
        contact.pressed = target.map(|target| target.id);
        contact.rests_at = Some(contact.position);
        contact.times = times;
        // A finger on a text field may want to scroll. If not, the field gets the keyboard later.
        let waits = pointer != Pointer::Mouse && target.is_some_and(Target::is_written_in);
        if !waits {
            self.focus = contact.pressed;
            self.focus_visible = false;
        }
        // What is dragged is never clicked, so this is where its double click shows.
        if times == 2
            && let Some(target) = target.filter(|target| target.sense == Sense::Drag)
        {
            self.interact(target.id).double = true;
        }
    }

    /// Lets go of a pointer, and returns the text field that a finger tapped.
    fn up(&mut self, pointer: Pointer, targets: &[Target]) -> Option<Id> {
        let contact = self.contacts.get_mut(&pointer)?;
        let (pressed, position) = (contact.pressed.take(), contact.position);
        let went_down_at = contact.rests_at.take();
        let has_moved = went_down_at.is_none();
        let has_strayed = went_down_at.is_none_or(|start| is_far(start, position));
        let times = contact.times;
        let released_on = pressed
            .and_then(|id| targets.iter().find(|target| target.id == id))
            .filter(|target| reaches(pointer, position, target));
        let is_click = |target: &&Target| {
            matches!(target.sense, Sense::Click | Sense::Rows)
                || (target.sense == Sense::Move && !has_moved)
        };
        if let Some(target) = released_on.filter(is_click) {
            let point = target.transform.undo(position);
            let at = Point::new(point.x - target.area.x, point.y - target.area.y);
            self.click_at(target.id, at);
            self.interact(target.id).double |= times == 2;
        }
        let held = pressed.and_then(|id| targets.iter().find(|target| target.id == id));
        if let Some(target) = held.filter(|target| target.sense.follows()) {
            self.interact(target.id).let_go_at = Some(position);
        }
        if pointer == Pointer::Mouse {
            return None;
        }
        self.contacts.remove(&pointer);
        let is_tap = |target: &&Target| {
            // A finger that dragged over the app's own text went there for something else.
            target.is_written_in() && !(target.types && has_strayed)
        };
        let tapped = released_on.filter(is_tap)?.id;
        self.focus = Some(tapped);
        self.focus_visible = false;
        Some(tapped)
    }

    fn key(&mut self, key: Key, down: bool, shift: bool, targets: &[Target]) {
        if key == Key::Tab {
            if down {
                self.step_focus(shift, targets);
            }
            return;
        }
        let Some(target) = targets.iter().find(|target| Some(target.id) == self.focus) else {
            return;
        };
        match (target.sense, key, down) {
            (Sense::Click | Sense::Move, Key::Enter, true) => self.interact(target.id).clicks += 1,
            (Sense::Click | Sense::Move, Key::Space, true) => self.space_held = Some(target.id),
            (Sense::Click | Sense::Move, Key::Space, false) => {
                if self.space_held.take() == Some(target.id) {
                    self.interact(target.id).clicks += 1;
                }
            }
            (Sense::Move, Key::Left | Key::Right | Key::Up | Key::Down, true) => {
                let far = if shift { SMALL_NUDGE } else { NUDGE };
                let nudged = &mut self.interact(target.id).nudged;
                match key {
                    Key::Left => nudged.x -= far,
                    Key::Right => nudged.x += far,
                    Key::Up => nudged.y -= far,
                    _ => nudged.y += far,
                }
            }
            (Sense::Rows, Key::Up, true) => self.interact(target.id).steps -= 1.0,
            (Sense::Rows, Key::Down, true) => self.interact(target.id).steps += 1.0,
            (Sense::Rows, Key::PageUp, true) => self.interact(target.id).steps -= PAGE_OF_ROWS,
            (Sense::Rows, Key::PageDown, true) => self.interact(target.id).steps += PAGE_OF_ROWS,
            (Sense::Rows, Key::Enter, true) => self.interact(target.id).double = true,
            (Sense::Drag, Key::Left | Key::Down, true) => self.interact(target.id).steps -= 1.0,
            (Sense::Drag, Key::Right | Key::Up, true) => self.interact(target.id).steps += 1.0,
            (Sense::Drag | Sense::Move | Sense::Rows, Key::Home, true) => {
                self.interact(target.id).set = Some(f32::NEG_INFINITY);
            }
            (Sense::Drag | Sense::Move | Sense::Rows, Key::End, true) => {
                self.interact(target.id).set = Some(f32::INFINITY)
            }
            _ => return,
        }
        self.focus_visible = true;
    }

    fn step_focus(&mut self, backwards: bool, targets: &[Target]) {
        self.space_held = None;
        self.focus_visible = true;
        let targets: Vec<&Target> = targets
            .iter()
            .filter(|target| !matches!(target.sense, Sense::Window | Sense::Read))
            .collect();
        if targets.is_empty() {
            self.focus = None;
            return;
        }
        let count = targets.len();
        let now = targets
            .iter()
            .position(|target| Some(target.id) == self.focus);
        let leaving = now.and_then(|index| targets[index].group);
        let start = now.unwrap_or(if backwards { 0 } else { count - 1 });
        let next = (1..=count)
            .map(|step| match backwards {
                false => (start + step) % count,
                true => (start + count - step) % count,
            })
            .find(|&index| leaving.is_none() || targets[index].group != leaving);
        // A window with nothing but one group still lets Tab go through it.
        let next = next.unwrap_or(if backwards { count - 1 } else { 0 });
        let entered = targets[next].group;
        let is_way_in = |target: &&&Target| target.group == entered && target.on;
        let on = targets.iter().find(is_way_in).filter(|_| entered.is_some());
        let first = targets.iter().find(|target| target.group == entered);
        let first = first.filter(|_| entered.is_some());
        self.focus = Some(on.or(first).map_or(targets[next].id, |target| target.id));
    }

    /**
        Goes through the group of the focused element, if the arrow keys lead through one. Returns
        whether the key meant that.
    */
    pub fn rove(&mut self, key: Key, targets: &[Target]) -> bool {
        let Some(target) = targets.iter().find(|target| Some(target.id) == self.focus) else {
            return false;
        };
        let Some((_, roving)) = target.group.filter(|_| target.sense == Sense::Click) else {
            return false;
        };
        let members: Vec<&Target> = targets
            .iter()
            .filter(|other| other.group == target.group && other.sense == Sense::Click)
            .collect();
        let now = members.iter().position(|member| member.id == target.id);
        let (now, last) = (now.unwrap_or(0), members.len() - 1);
        let next = match (key, roving.across) {
            (Key::Left, true) | (Key::Up, false) => now.checked_sub(1).unwrap_or(last),
            (Key::Right, true) | (Key::Down, false) => (now + 1) % members.len(),
            (Key::Home, _) => 0,
            (Key::End, _) => last,
            (Key::Left | Key::Right, false) => {
                let step = if key == Key::Left { -1.0 } else { 1.0 };
                self.interact(target.id).steps += step;
                self.focus_visible = true;
                return true;
            }
            _ => return false,
        };
        let next = members[next].id;
        if roving.picks && next != target.id {
            self.interact(next).clicks += 1;
        }
        self.focus = Some(next);
        self.focus_visible = true;
        true
    }
}

/// Whether a pointer went further than a hand shakes.
fn is_far(start: Point, now: Point) -> bool {
    (now.x - start.x).hypot(now.y - start.y) >= SHAKE
}

/// The element a pointer is on. The one drawn last wins, because it is on top.
fn hit(pointer: Pointer, position: Point, targets: &[Target]) -> Option<&Target> {
    let exact = targets
        .iter()
        .rev()
        .find(|target| target.contains(position));
    if exact.is_some() || pointer == Pointer::Mouse {
        return exact;
    }
    targets
        .iter()
        .filter(|target| reaches(pointer, position, target))
        .min_by(|a, b| a.distance_to(position).total_cmp(&b.distance_to(position)))
}

fn reaches(pointer: Pointer, position: Point, target: &Target) -> bool {
    if target.contains(position) {
        return true;
    }
    let small =
        target.area.width.min(target.area.height) * target.transform.scale < COMFORTABLE_TARGET;
    matches!(pointer, Pointer::Finger(_))
        && small
        && target.is_visible_at(position)
        && target.distance_to(position) <= FINGER_REACH
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOUSE: Pointer = Pointer::Mouse;

    fn id(number: u64) -> Id {
        Id::ROOT.child(number)
    }

    /// Two buttons and a slider, side by side with a gap between them.
    fn targets() -> [Target; 3] {
        let target = |number, sense| {
            let area = Area::new(number as f32 * 60.0, 0.0, 30.0, 30.0);
            Target {
                id: id(number),
                area,
                sense,
                types: false,
                transform: STILL,
                form: None,
                clip: None,
                node: 0,
                layer: None,
                group: None,
                on: false,
            }
        };
        [
            target(0, Sense::Click),
            target(1, Sense::Click),
            target(2, Sense::Drag),
        ]
    }

    fn at(number: u64) -> Point {
        Point::new(number as f32 * 60.0 + 15.0, 15.0)
    }

    fn clicks(input: &Input, number: u64) -> u32 {
        input.interaction(id(number)).clicks
    }

    fn key(key: Key, down: bool) -> Event {
        Event::Key {
            key,
            down,
            held: Held::default(),
        }
    }

    fn send(input: &mut Input, events: &[Event]) {
        for event in events {
            input.handle(event.clone(), &targets());
        }
    }

    #[test]
    fn shift_turns_undo_into_redo() {
        assert_eq!(Shortcut::for_letter('z', false), Some(Shortcut::Undo));
        assert_eq!(Shortcut::for_letter('z', true), Some(Shortcut::Redo));
        assert_eq!(Shortcut::for_letter('b', false), None);
    }

    #[test]
    fn arrows_go_through_a_group_and_tab_goes_past_it() {
        let group = Some((
            id(9),
            Roving {
                across: true,
                picks: true,
            },
        ));
        let mut targets = targets().to_vec();
        targets[0].group = group;
        targets[1].group = group;
        targets[1].on = true;
        let mut input = Input::default();
        input.handle(key(Key::Tab, true), &targets);
        assert_eq!(input.focus(), Some(id(1)), "the one that is on comes first");
        assert!(input.rove(Key::Right, &targets));
        assert_eq!(input.focus(), Some(id(0)));
        assert_eq!(clicks(&input, 0), 1);
        assert!(!input.rove(Key::Down, &targets));
        input.handle(key(Key::Tab, true), &targets);
        assert_eq!(input.focus(), Some(id(2)));
    }

    #[test]
    fn a_click_needs_down_and_up_on_the_same_button() {
        let mut input = Input::default();
        send(
            &mut input,
            &[Event::Moved(MOUSE, at(0)), Event::Down(MOUSE)],
        );
        assert!(input.is_pressed(id(0), &targets()));
        assert_eq!(clicks(&input, 0), 0);
        send(&mut input, &[Event::Up(MOUSE)]);
        assert_eq!(clicks(&input, 0), 1);
    }

    #[test]
    fn fast_clicks_are_handed_over_one_by_one() {
        let mut input = Input::default();
        let click = [Event::Down(MOUSE), Event::Up(MOUSE)];
        send(&mut input, &[Event::Moved(MOUSE, at(0))]);
        send(&mut input, &[click.clone(), click].concat());
        assert_eq!(clicks(&input, 0), 2);
        assert!(input.finish_interactions());
        assert_eq!(clicks(&input, 0), 1);
        assert!(input.finish_interactions());
        assert!(!input.finish_interactions());
    }

    #[test]
    fn letting_go_elsewhere_cancels() {
        let mut input = Input::default();
        send(
            &mut input,
            &[Event::Moved(MOUSE, at(0)), Event::Down(MOUSE)],
        );
        send(&mut input, &[Event::Moved(MOUSE, at(1)), Event::Up(MOUSE)]);
        assert_eq!(clicks(&input, 0), 0);
        assert_eq!(clicks(&input, 1), 0);
    }

    #[test]
    fn two_fingers_hold_two_buttons() {
        let mut input = Input::default();
        let (one, two) = (Pointer::Finger(1), Pointer::Finger(2));
        send(&mut input, &[Event::Moved(one, at(0)), Event::Down(one)]);
        send(&mut input, &[Event::Moved(two, at(1)), Event::Down(two)]);
        assert!(input.is_pressed(id(0), &targets()) && input.is_pressed(id(1), &targets()));
        send(&mut input, &[Event::Up(two)]);
        assert_eq!(clicks(&input, 1), 1);
        assert!(
            input.is_pressed(id(0), &targets()),
            "the first finger is still down"
        );
    }

    #[test]
    fn fingers_may_miss_a_little_and_a_mouse_may_not() {
        let (targets, finger) = (targets(), Pointer::Finger(1));
        let near = Point::new(35.0, 15.0);
        assert!(hit(MOUSE, near, &targets).is_none());
        assert_eq!(
            hit(finger, near, &targets).map(|target| target.id),
            Some(id(0))
        );
        assert!(hit(finger, Point::new(15.0, 60.0), &targets).is_none());
    }

    #[test]
    fn the_keyboard_can_do_what_the_mouse_does() {
        let mut input = Input::default();
        send(
            &mut input,
            &[
                key(Key::Tab, true),
                key(Key::Tab, true),
                key(Key::Space, true),
            ],
        );
        assert_eq!(input.visible_focus(), Some(id(1)));
        assert!(input.is_pressed(id(1), &targets()));
        send(&mut input, &[key(Key::Space, false)]);
        assert_eq!(clicks(&input, 1), 1);
        input.finish_interactions();
        send(&mut input, &[key(Key::Enter, true)]);
        assert_eq!(clicks(&input, 1), 1);
    }

    #[test]
    fn tab_goes_around_both_ways() {
        let mut input = Input::default();
        let back = Event::Key {
            key: Key::Tab,
            down: true,
            held: Held {
                shift: true,
                word: false,
            },
        };
        send(&mut input, &[back]);
        assert_eq!(input.focus(), Some(id(2)));
        send(&mut input, &[key(Key::Tab, true)]);
        assert_eq!(input.focus(), Some(id(0)));
        input.handle(key(Key::Tab, true), &[]);
        assert_eq!(input.focus(), None);
    }

    #[test]
    fn a_mouse_click_hides_the_focus_ring() {
        let mut input = Input::default();
        send(
            &mut input,
            &[
                key(Key::Tab, true),
                Event::Moved(MOUSE, at(0)),
                Event::Down(MOUSE),
            ],
        );
        assert_eq!(input.focus(), Some(id(0)));
        assert_eq!(input.visible_focus(), None);
    }

    #[test]
    fn sliders_follow_the_drag_and_the_arrow_keys() {
        let mut input = Input::default();
        send(
            &mut input,
            &[Event::Moved(MOUSE, at(2)), Event::Down(MOUSE)],
        );
        send(&mut input, &[Event::Moved(MOUSE, Point::new(500.0, 15.0))]);
        assert_eq!(
            input.interaction(id(2)).dragged,
            Point::new(500.0 - at(2).x, 0.0)
        );
        assert!(input.is_pressed(id(2), &targets()));
        send(
            &mut input,
            &[
                Event::Up(MOUSE),
                key(Key::Right, true),
                key(Key::Down, true),
            ],
        );
        assert_eq!(input.interaction(id(2)).steps, 0.0);
    }

    #[test]
    fn moving_over_nothing_changes_nothing() {
        let mut input = Input::default();
        let quiet = input.handle(Event::Moved(MOUSE, Point::new(45.0, 80.0)), &targets());
        assert_eq!(quiet, Changes::default());
        let entered = input.handle(Event::Moved(MOUSE, at(0)), &targets());
        assert_eq!(
            entered,
            Changes {
                interaction: false,
                appearance: true,
                tapped: None,
            }
        );
        let within = input.handle(Event::Moved(MOUSE, Point::new(16.0, 16.0)), &targets());
        assert_eq!(within, Changes::default());
    }

    #[test]
    fn losing_the_window_lets_go_of_everything() {
        let mut input = Input::default();
        send(
            &mut input,
            &[
                Event::Moved(MOUSE, at(0)),
                Event::Down(MOUSE),
                Event::Blurred,
            ],
        );
        send(&mut input, &[Event::Up(MOUSE)]);
        assert_eq!(clicks(&input, 0), 0);
    }

    #[test]
    fn screen_readers_can_only_reach_what_exists() {
        let mut input = Input::default();
        send(
            &mut input,
            &[Event::Activate(id(1)), Event::Activate(id(99))],
        );
        assert_eq!(clicks(&input, 1), 1);
        assert_eq!(clicks(&input, 99), 0);
    }

    #[test]
    fn something_movable_is_clicked_unless_it_was_moved() {
        let mut target = targets()[0].clone();
        target.sense = Sense::Move;
        let targets = [target];
        let mut input = Input::default();
        let go = |input: &mut Input, event| input.handle(event, &targets);
        go(&mut input, Event::Moved(MOUSE, at(0)));
        go(&mut input, Event::Down(MOUSE));
        let near = Point::new(at(0).x + SHAKE / 2.0, at(0).y);
        go(&mut input, Event::Moved(MOUSE, near));
        assert_eq!(input.interaction(id(0)), Interaction::default());
        go(&mut input, Event::Up(MOUSE));
        assert_eq!(input.interaction(id(0)).clicks, 1);
        input.finish_interactions();

        go(&mut input, Event::Moved(MOUSE, at(0)));
        go(&mut input, Event::Down(MOUSE));
        let far = Point::new(at(0).x + 20.0, at(0).y - 9.0);
        go(&mut input, Event::Moved(MOUSE, far));
        let moved = input.interaction(id(0));
        assert_eq!((moved.clicks, moved.dragged), (0, Point::new(20.0, -9.0)));
        // Back on it, but not a click any more.
        go(&mut input, Event::Moved(MOUSE, at(0)));
        go(&mut input, Event::Up(MOUSE));
        assert_eq!(input.interaction(id(0)).clicks, 0);
    }

    #[test]
    fn arrow_keys_move_something_movable_both_ways() {
        let mut target = targets()[0].clone();
        target.sense = Sense::Move;
        let mut input = Input {
            focus: Some(id(0)),
            ..Input::default()
        };
        for (key, shift) in [(Key::Right, false), (Key::Down, false), (Key::Up, true)] {
            let held = Held {
                shift,
                ..Held::default()
            };
            let down = true;
            input.handle(Event::Key { key, down, held }, &[target.clone()]);
        }
        let nudged = input.interaction(id(0)).nudged;
        assert_eq!(nudged, Point::new(NUDGE, NUDGE - SMALL_NUDGE));
    }
}
