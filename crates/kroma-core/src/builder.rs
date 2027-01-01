//! What controls are built with. Kroma's own controls use nothing else.

use std::any::{Any, TypeId};
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use crate::cursor::Cursor;
use crate::edit::{Editors, Manner, Shown};
use crate::element::{Element, Tree};
use crate::engine::{Asks, Carry, Children, News, WINDOW_MARGIN, ZOOMS};
use crate::geometry::{Area, Point, Size};
use crate::hash::{FastHasher, FastMap};
use crate::id::Id;
use crate::image::Image;
use crate::input::{Input, Interaction, Modifiers, Pointer, Roving, Sense, Target};
use crate::keys::Keys;
use crate::layout::BoxLayout;
use crate::look::{Look, line_look};
use crate::path::Path;
use crate::popup::Popups;
use crate::rich::Highlighter;
use crate::scroll::{Scrolling, Scrolls, Want, across_of};
use crate::semantics::{Role, Value};
use crate::style::Style;
use crate::text::{FontError, TextCache, TextEngine, TextSpec};
use crate::theme::Theme;
use crate::typing::{Selection, Typing};
use crate::wake::Waker;
use crate::window::Screen;

/// Describes the elements of one frame, from top to bottom.
pub struct Builder<'a> {
    pub(crate) tree: &'a mut Tree,
    pub(crate) input: &'a Input,
    pub(crate) modifiers: Modifiers,
    pub(crate) carry: &'a mut Option<Carry>,
    /// Where in the window the last frame showed the elements that wanted to know.
    pub(crate) places: &'a FastMap<Id, Area>,
    pub(crate) window_handle: Option<&'a Rc<dyn Any>>,
    /// What the app wants to give the keyboard to.
    pub(crate) wants_focus: &'a mut Option<Id>,
    pub(crate) targets: &'a [Target],
    /// What popups cover, which can't be hit.
    pub(crate) behind: &'a [Target],
    pub(crate) popups: &'a mut Popups,
    /// The owners of the popups that are being described, from the outside in.
    pub(crate) within: Vec<Id>,
    pub(crate) memory: &'a mut FastMap<Id, f32>,
    /// How large the last layout made the elements that wanted to know.
    pub(crate) sizes: &'a FastMap<Id, Size>,
    pub(crate) wanted: &'a mut Vec<(Id, Want)>,
    pub(crate) news: &'a News,
    pub(crate) asks: &'a mut Asks,
    pub(crate) waker: &'a Waker,
    pub(crate) full_screen: bool,
    pub(crate) maximized: bool,
    pub(crate) see_through: bool,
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
    /// Physical pixels in one logical pixel, with the zoom.
    pub(crate) scale: f32,
    pub(crate) zoom: f32,
    /// Whether the window has the keyboard.
    pub(crate) is_active: bool,
    /// What tells this window from the others.
    pub(crate) own: Id,
    /// The windows that this one opened.
    pub(crate) windows: &'a mut Children,
    pub(crate) screens: &'a Rc<[Screen]>,
    /// The screen that the window is on, and where on it.
    pub(crate) screen: Option<&'a Screen>,
    pub(crate) position: Option<Point>,
    pub(crate) next_key: Option<u64>,
    pub(crate) one_line: bool,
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

/// A shortcut that the app asks for.
pub(crate) struct Listener {
    pub keys: Keys,
    /// Whether it was asked for inside a popup.
    pub in_popup: bool,
    /// Whether it counts again and again while the keys are held.
    pub repeats: bool,
}

/// Elements that ask for more than clicks and drags.
#[derive(Default)]
pub(crate) struct Watched {
    /// They want to know where on them the mouse is.
    pub pointer: Vec<Id>,
    /// They use the wheel themselves.
    pub wheel: Vec<Id>,
    /// Shortcuts of the app.
    pub keys: Vec<Listener>,
    /// Whether the app wants to know before the window closes.
    pub closing: bool,
    /// They depend on how large the layout makes them.
    pub sizes: Vec<Id>,
    /// They depend on where in the window they are.
    pub places: Vec<Id>,
    /// Whether it matters which keys are held.
    pub modifiers: bool,
    /// Whether it matters what screens there are.
    pub screens: bool,
    /// Whether it matters where the window is.
    pub position: bool,
    /// Whether it matters if the window has the keyboard.
    pub focus: bool,
    /// Who wants to know what the user pastes outside a text field.
    pub text: Listeners,
    pub images: Listeners,
}

/// Which parts of the window ask for something. What is behind a dialog isn't heard.
#[derive(Clone, Copy, Default)]
pub(crate) struct Listeners {
    pub in_popup: bool,
    pub elsewhere: bool,
}

impl Listeners {
    fn add(&mut self, in_popup: bool) {
        if in_popup {
            self.in_popup = true;
        } else {
            self.elsewhere = true;
        }
    }
}

impl Watched {
    pub fn clear(&mut self) {
        self.pointer.clear();
        self.wheel.clear();
        self.keys.clear();
        self.closing = false;
        self.sizes.clear();
        self.places.clear();
        self.modifiers = false;
        self.screens = false;
        self.position = false;
        self.focus = false;
        self.text = Listeners::default();
        self.images = Listeners::default();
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
        self.windows.fonts_added = true;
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

    /// Keeps every text in `content` on one line, as in a table.
    pub fn on_one_line(&mut self, content: impl FnOnce(&mut Self)) {
        let outside = std::mem::replace(&mut self.one_line, true);
        content(self);
        self.one_line = outside;
    }

    /// Whether texts stay on one line here.
    pub fn is_on_one_line(&self) -> bool {
        self.one_line
    }

    /// Keeps the words of an element on one line, and draws them so.
    pub fn set_one_line(&mut self, element: ElementRef) {
        let element = &mut self.tree.nodes[element.0].element;
        element.one_line = true;
        element.look = Rc::new(line_look);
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

    /**
        Whether the user has just pressed some keys, or still holds them down if that counts
        again and again. They are only looked for while this is asked.
    */
    pub fn pressed_keys(&mut self, keys: Keys, repeats: bool) -> bool {
        let mut pressed = self.news.keys.iter();
        let is_pressed = pressed.any(|(now, again)| (repeats || !again) && keys.match_with(now));
        self.watched.keys.push(Listener {
            keys,
            in_popup: !self.within.is_empty(),
            repeats,
        });
        is_pressed
    }

    /**
        Text that the user has just pasted while no text field has the keyboard. It is only read
        from the clipboard while this is asked.
    */
    pub fn pasted_text(&mut self) -> Option<Rc<str>> {
        self.watched.text.add(!self.within.is_empty());
        self.news.pasted_text.clone()
    }

    /// A picture that the user has just pasted. It is only looked for while this is asked.
    pub fn pasted_image(&mut self) -> Option<Image> {
        self.watched.images.add(!self.within.is_empty());
        self.news.pasted_image.clone()
    }

    /// Files that the user has just dropped on the window.
    pub fn dropped(&self) -> &[PathBuf] {
        &self.news.dropped
    }

    /// Whether the user has just tried to close the window, which then waits for [`Asks::close`].
    pub fn close_asked(&mut self) -> bool {
        self.watched.closing = true;
        self.news.close_asked
    }

    /// Closes the window as if the user had used the system's button.
    pub fn ask_to_close(&mut self) {
        self.asks.close_asked = true;
    }

    /// What the window should do after this frame.
    pub fn asks(&mut self) -> &mut Asks {
        self.asks
    }

    /// Changes the theme of the whole window, also for what is already described.
    pub fn set_theme(&mut self, theme: Theme) {
        self.asks.theme = Some(theme);
    }

    /// Changes the space between the window's edges and everything in it.
    pub fn set_margin(&mut self, margin: f32) {
        let more = margin - self.tree.nodes[0].theme.spacing * WINDOW_MARGIN;
        let window = &mut self.tree.nodes[0].element;
        // The theme may say something else for all windows.
        window.style.padding = None;
        let padding = &mut window.layout.padding;
        padding.left += more;
        padding.right += more;
        padding.top += more;
        padding.bottom += more;
    }

    /// The computer's screens. The app's code runs again when they change while this is asked.
    pub fn screens(&mut self) -> Rc<[Screen]> {
        self.watched.screens = true;
        self.screens.clone()
    }

    /// The screen that most of the window is on. Asking for it again tells when that changes.
    pub fn screen(&mut self) -> Option<Screen> {
        self.watched.position = true;
        self.screen.cloned()
    }

    /**
        Where the window's top left corner is, in logical pixels from the corner of its screen.
        The app's code runs again when the window moves while this is asked.
    */
    pub fn position(&mut self) -> Option<Point> {
        self.watched.position = true;
        self.position
    }

    /// Whether the window fills the whole screen.
    pub fn is_full_screen(&self) -> bool {
        self.full_screen
    }

    /// Whether the window is as large as the screen allows.
    pub fn is_maximized(&self) -> bool {
        self.maximized
    }

    /// Whether the window has the keyboard. The app's code runs again when that changes while this
    /// is asked.
    pub fn has_focus(&mut self) -> bool {
        self.watched.focus = true;
        self.is_active
    }

    /// How much larger than usual everything in the window is.
    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    /// Makes everything in the window larger or smaller, within [`ZOOMS`]. Nonsense does nothing.
    pub fn set_zoom(&mut self, zoom: f32) {
        if zoom.is_finite() {
            self.asks.zoom = Some(zoom.clamp(*ZOOMS.start(), *ZOOMS.end()));
        }
    }

    /// Whether what is behind the window shows where nothing is drawn.
    pub fn is_see_through(&self) -> bool {
        self.see_through
    }

    /// Something that wakes the window from another thread.
    pub fn waker(&self) -> Waker {
        self.waker.clone()
    }

    /// Puts text on the clipboard.
    pub fn copy(&mut self, text: String) {
        self.editors.copied = Some(text);
    }

    /// Seconds since the app started, without the time in which nothing moved.
    pub fn now(&self) -> f64 {
        self.clock.now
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
        let popup = element.popup;
        let index = self
            .tree
            .open(element, self.next_key.take(), self.theme.clone());
        self.within.extend(popup.map(|popup| popup.owner));
        content(self);
        if popup.is_some() {
            self.within.pop();
        }
        self.tree.close();
        ElementRef(index)
    }

    /// Whether the user has opened the menu that belongs to an element.
    pub fn is_open(&self, owner: Id) -> bool {
        self.popups.is_open(owner)
    }

    /// Opens the menu that belongs to an element, at a point of the window or beside the element.
    pub fn open(&mut self, owner: Id, at: Option<Point>) {
        self.popups.open(owner, at, &self.within);
    }

    /// Closes the menu that belongs to an element.
    pub fn close(&mut self, owner: Id) {
        self.popups.close(owner);
    }

    /// Closes every menu, as after something in one was picked.
    pub fn close_menus(&mut self) {
        self.popups.close_all();
    }

    /// Where in the window the user asked for the menu of an element.
    pub fn asked_at(&self, owner: Id) -> Option<Point> {
        self.popups.asked_at(owner)
    }

    /// Whether the user has just closed what belongs to an element, with Escape for example.
    pub fn was_dismissed(&self, owner: Id) -> bool {
        self.popups.was_dismissed(owner)
    }

    /// What a control has noted about an element, for things no app wants to keep track of.
    pub fn recall(&self, id: Id) -> Option<f32> {
        self.memory.get(&id).copied()
    }

    /// Notes something about an element, for as long as the window is open.
    pub fn remember(&mut self, id: Id, noted: f32) {
        self.memory.insert(id, noted);
    }

    /// Forgets what was noted about an element.
    pub fn forget(&mut self, id: Id) {
        self.memory.remove(&id);
    }

    /**
        How large the last layout made an element, or nothing if there hasn't been one yet. When a
        layout turns out otherwise, the app's code runs again before anything is drawn.
    */
    pub fn laid_out_size(&mut self, id: Id) -> Option<Size> {
        self.watched.sizes.push(id);
        self.sizes.get(&id).copied()
    }

    /**
        Where in the window an element is, as far as the last frame knew. While this is asked, the
        app's code runs again whenever that changes, also by scrolling.
    */
    pub fn place(&mut self, element: ElementRef) -> Option<Area> {
        let id = self.id(element);
        self.watched.places.push(id);
        self.places.get(&id).copied()
    }

    /// What the window layer knows the window by, if there is a window.
    pub fn window_handle(&self) -> Option<&Rc<dyn Any>> {
        self.window_handle
    }

    /**
        Lets the mouse take what an element stands for to another one. `payload` is only called
        when that begins. An element that reacts to nothing can then be clicked too.
    */
    pub fn set_carries<T: 'static>(&mut self, element: ElementRef, payload: impl FnOnce() -> T) {
        let id = self.id(element);
        let own = &mut self.tree.nodes[element.0].element;
        own.carries = true;
        if own.sense == Sense::Nothing {
            own.sense = Sense::Click;
        }
        if let Some(carry) = self.carry.as_mut().filter(|carry| carry.from == id) {
            carry.payload.get_or_insert_with(|| Rc::new(payload()));
        }
    }

    /// Lets things of one type be dropped on an element. Returns where one is over it right now.
    pub fn set_accepts<T: 'static>(&mut self, element: ElementRef) -> Option<Point> {
        self.tree.nodes[element.0].element.accepts = Some(TypeId::of::<T>());
        let id = self.id(element);
        let (over, at) = self.carry.as_ref()?.over?;
        (over == id).then_some(at)
    }

    /// What the user has just dropped on an element, and where on it.
    pub fn landed<T: Clone + 'static>(&self, element: ElementRef) -> Option<(T, Point)> {
        let landed = self.news.landed.as_ref()?;
        let payload = landed.payload.downcast_ref::<T>()?;
        (landed.on == self.id(element)).then(|| (payload.clone(), landed.at))
    }

    /// Makes the arrow keys go through what is inside an element.
    pub fn set_roves(&mut self, element: ElementRef, roving: Roving) {
        self.tree.nodes[element.0].element.roves = Some(roving);
    }

    /// The closest element with this name around what is described now.
    pub fn around(&self, name: &str) -> Option<Id> {
        self.tree.around(name)
    }

    /// How many elements with this name are around what is described now.
    pub fn depth(&self, name: &str) -> usize {
        self.tree.depth(name)
    }

    /// What the user is typing somewhere, before it means something to the app.
    pub fn draft(&self, id: Id) -> Option<&str> {
        self.editors.draft(id)
    }

    /// Keeps what the user is typing as long as the field shows, or forgets it.
    pub fn keep_draft(&mut self, id: Id, draft: Option<String>) {
        self.editors.keep_draft(id, draft);
    }

    /// Notes whether what an element opens or folds away shows.
    pub fn set_expanded(&mut self, element: ElementRef, expanded: bool) {
        self.tree.nodes[element.0].element.expanded = Some(expanded);
    }

    /// The identity of the element that is being described.
    pub fn open_id(&self) -> Id {
        self.tree.open_id()
    }

    /// Lets the right mouse button and the menu key ask for an element's own menu.
    pub fn set_has_menu(&mut self, element: ElementRef) {
        self.tree.nodes[element.0].element.has_menu = true;
    }

    /// Sets the words that show after the mouse has rested on an element.
    pub fn set_tip(&mut self, element: ElementRef, words: &str) {
        self.tree.nodes[element.0].element.tip = Some(words.into());
    }

    /// Sets what the mouse looks like over an element.
    pub fn set_cursor(&mut self, element: ElementRef, cursor: Cursor) {
        self.tree.nodes[element.0].element.cursor = Some(cursor);
    }

    /// How large some words are on one line, in the font of an element.
    pub fn measure(&mut self, element: ElementRef, words: &str) -> Size {
        let spec = TextSpec {
            text: words.into(),
            ..self.tree.nodes[element.0].text_spec()
        };
        self.text.shape(self.engine, &spec, None).size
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

    /// Scrolls so that a stretch of the content shows, measured from where the content starts.
    pub fn show_stretch(&mut self, element: ElementRef, from: f32, to: f32) {
        let id = self.id(element);
        self.wanted.push((id, Want::Stretch(from, to)));
    }

    /// Whether the user moves around with the keyboard, so it has to show where they are.
    pub fn shows_focus(&self) -> bool {
        self.input.shows_focus()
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
        let node = &mut self.tree.nodes[element.0];
        node.element.disabled = disabled;
        let end = node.end;
        // The links in a text are a part of it, unlike what a box holds.
        for inside in &mut self.tree.nodes[element.0 + 1..end] {
            if inside.element.part.is_some() {
                inside.element.disabled = disabled;
            }
        }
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
        let mut measure = |spec: &TextSpec, width: Option<f32>| cache.page(engine, spec, width);
        let (outcome, shown) = self
            .editors
            .work(node.id, text, field.manner(), font, &mut measure);
        let hint = std::mem::take(&mut field.hint);
        *field = Shown { hint, ..shown };
        node.element.changed = outcome.changed;
        node.element.submitted = outcome.submitted;
    }

    /**
        Lets an element take in typing by itself, and hands over what came since the last time the
        app's code ran. It can be pressed and dragged on then, if it reacted to nothing before.
    */
    pub fn typed(&mut self, element: ElementRef) -> Vec<Typing> {
        let node = &mut self.tree.nodes[element.0];
        node.element.types = true;
        if node.element.sense == Sense::Nothing {
            node.element.sense = Sense::Drag;
        }
        let id = node.id;
        let typed = self.news.typed.iter().filter(|(to, _)| *to == id);
        typed.map(|(_, typing)| typing.clone()).collect()
    }

    /// Sets whether the Tab key does something in an element instead of leading to the next one.
    pub fn set_takes_tab(&mut self, element: ElementRef, takes_tab: bool) {
        self.tree.nodes[element.0].element.takes_tab = takes_tab;
    }

    /// Says where the caret is that an element draws by itself, from its top left corner.
    pub fn set_caret(&mut self, element: ElementRef, caret: Area) {
        self.tree.nodes[element.0].element.caret = Some(caret);
    }

    /// Tells screen readers what an element says and what of it is selected.
    pub fn set_written(&mut self, element: ElementRef, text: Rc<str>, selection: Selection) {
        let element = &mut self.tree.nodes[element.0].element;
        element.selection = Some(selection.within(&text));
        element.text = Some(text);
    }

    /// Sets whether Enter sends a text with many lines, so that only Shift and Enter break a line.
    pub fn set_enter_sends(&mut self, element: ElementRef, sends: bool) {
        let id = self.id(element);
        if self.tree.nodes[element.0].element.field.is_some() {
            self.editors.send_on_enter(id, sends);
        }
    }

    /// Lets the user read and copy what is in a text field, but not change it.
    pub fn set_read_only(&mut self, element: ElementRef, read_only: bool) {
        let id = self.id(element);
        if let Some(field) = &mut self.tree.nodes[element.0].element.field {
            field.read_only = read_only;
            self.editors.protect(id, read_only);
        }
    }

    /// Sets whether the Tab key moves the lines of a text field, instead of leading on.
    pub fn set_indents(&mut self, element: ElementRef, indents: bool) {
        let node = &mut self.tree.nodes[element.0].element;
        node.takes_tab = indents && node.field.as_ref().is_some_and(|field| field.many_lines);
    }

    /// Lets the user take back what the app changes in a text field, as if it had been typed.
    pub fn set_undoable(&mut self, element: ElementRef, undoable: bool) {
        let id = self.id(element);
        if self.tree.nodes[element.0].element.field.is_some() {
            self.editors.keep_undo(id, undoable);
        }
    }

    /// Sets whether long lines in a text field go on to the right, and not below.
    pub fn set_long_lines(&mut self, element: ElementRef, long_lines: bool) {
        self.change_field(element, |field| {
            field.long_lines = long_lines && field.many_lines
        });
    }

    /// Sets whether the number of each line shows beside it.
    pub fn set_numbers(&mut self, element: ElementRef, numbers: bool) {
        self.change_field(element, |field| field.numbers = numbers && field.many_lines);
    }

    fn change_field(&mut self, element: ElementRef, change: impl FnOnce(&mut Shown)) {
        if let Some(field) = &mut self.tree.nodes[element.0].element.field {
            change(field);
        }
    }

    /// What is selected in a text field, unless its text is a secret.
    pub fn selection(&self, element: ElementRef) -> Option<Selection> {
        self.tree.nodes[element.0]
            .element
            .field
            .as_ref()?
            .selection()
    }

    /// Selects a part of what is in a text field, and shows it.
    pub fn select(&mut self, element: ElementRef, selection: Selection) {
        let id = self.id(element);
        let shown = &mut self.tree.nodes[element.0].element.field;
        let Some(shown) = shown.as_mut().filter(|shown| !shown.secret) else {
            return;
        };
        let (anchor, caret) = self.editors.select(id, selection);
        shown.selected = anchor.min(caret.index)..anchor.max(caret.index);
        shown.caret = caret;
    }

    /// How far an element is scrolled, across and down.
    pub fn scroll_position(&self, element: ElementRef) -> Point {
        let node = &self.tree.nodes[element.0];
        let Some(scrolling) = &node.element.scrolling else {
            return Point::default();
        };
        let along = scrolling.axis.point(self.scrolls.position(node.id));
        let across = self.scrolls.position(across_of(node.id));
        Point::new(along.x + across, along.y)
    }

    /// Scrolls an element to a place at once.
    pub fn scroll_to(&mut self, element: ElementRef, place: Point) {
        let id = self.id(element);
        self.wanted.push((id, Want::Place(place)));
    }

    /// Gives the lines of a text field colors.
    pub fn set_highlighter(&mut self, element: ElementRef, highlighter: Highlighter) {
        self.tree.nodes[element.0].element.highlighter = Some(highlighter);
    }

    /// Lets the user select the label of an element with the mouse, and copy it.
    pub fn set_selectable(&mut self, element: ElementRef, selectable: bool) {
        let node = &mut self.tree.nodes[element.0];
        if !selectable {
            node.element.selected = None;
            node.element.sense = Sense::Nothing;
            return;
        }
        let manner = Manner {
            many_lines: true,
            read_only: true,
            ..Manner::default()
        };
        let font = node.text_spec();
        let mut label = node.element.label.to_string();
        let (cache, engine) = (&mut *self.text, &mut *self.engine);
        let mut measure = |spec: &TextSpec, width: Option<f32>| cache.page(engine, spec, width);
        let (_, shown) = self
            .editors
            .work(node.id, &mut label, manner, font, &mut measure);
        node.element.sense = Sense::Read;
        node.element.selected = Some(shown.selected);
    }

    /// Which part of its label the user has just clicked.
    pub fn clicked_part(&self, element: ElementRef) -> Option<usize> {
        self.tree.nodes[element.0].element.clicked_part
    }

    /// Notes which part of its label the user has clicked.
    pub fn set_clicked_part(&mut self, element: ElementRef, part: usize) {
        self.tree.nodes[element.0].element.clicked_part = Some(part);
    }

    /// Sets what an empty text field says about what belongs in it.
    pub fn set_hint(&mut self, element: ElementRef, hint: &str) {
        if let Some(field) = &mut self.tree.nodes[element.0].element.field {
            field.hint = hint.into();
        }
    }

    /**
        Which keys are held, or were held when the user did what the code hears about now. While
        this is asked, the code runs again whenever they change.
    */
    pub fn modifiers(&mut self) -> Modifiers {
        self.watched.modifiers = true;
        self.modifiers
    }

    /// Gives the keyboard to an element, if it takes one and nothing lies over it.
    pub fn request_focus(&mut self, element: ElementRef) {
        *self.wants_focus = Some(self.id(element));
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

    /// What an element is called.
    pub fn label(&self, element: ElementRef) -> Rc<str> {
        self.tree.nodes[element.0].element.label.clone()
    }

    /// Where a pointer holds an element down, from the element's top left corner.
    pub fn held_at(&mut self, element: ElementRef) -> Option<Point> {
        *self.reads_hover = true;
        let id = self.id(element);
        let position = self.input.holding(id);
        self.on_element(id, position.or(self.interaction(element).let_go_at)?)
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
        pixels. Down and right are positive. Nothing around the element scrolls then.
    */
    pub fn scrolled(&mut self, element: ElementRef) -> Point {
        self.watched.wheel.push(self.id(element));
        self.interaction(element).scrolled
    }

    /// Turns a place in the window into one on an element.
    fn on_element(&self, id: Id, position: Point) -> Option<Point> {
        let target = self.target(id)?;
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
        self.target(self.id(element)).map(|target| target.area)
    }

    fn target(&self, id: Id) -> Option<&Target> {
        let mut all = self.targets.iter().chain(self.behind);
        all.find(|target| target.id == id)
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
