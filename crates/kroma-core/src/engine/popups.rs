//! What open menus and dialogs change about a window: what can be reached, and by which keys.

use std::ops::Range;

use super::Engine;
use crate::geometry::{Area, Point};
use crate::id::Id;
use crate::input::{Event, Key, Pointer, Sense, Target};
use crate::popup::{self, Anchor, Popup, PopupKind};

/// A popup of the last layout.
#[derive(Clone, Copy, Debug)]
pub(super) struct Layer {
    popup: Popup,
    /// The first node in it, and the one just past the last.
    from: usize,
    to: usize,
    /// What had the keyboard before it opened.
    returns: Option<Id>,
}

/// The way a menu's selection goes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Step {
    Next,
    Previous,
    First,
    Last,
}

/// The name of elements that open a menu beside them when the mouse gets there.
const SUBMENU: &str = "submenu";
/// A mouse that moves this much more sideways than up or down is on its way into a submenu.
const HEADING: f32 = 0.35;

impl Engine {
    /**
        Lets open menus and dialogs react to an event first. Returns whether they need a new
        frame, and what is left for all others.
    */
    pub(super) fn popup_with(&mut self, event: Event) -> (bool, Option<Event>) {
        let Some(&top) = self.layers.last() else {
            return (false, Some(event));
        };
        match event {
            Event::Key {
                key: Key::Escape,
                down,
                ..
            } => {
                if down {
                    self.dismiss(top.popup.owner);
                }
                (down, None)
            }
            Event::Blurred => {
                self.popups.close_all();
                self.stale = true;
                (true, Some(event))
            }
            _ if top.popup.kind == PopupKind::Dialog => (false, Some(event)),
            Event::MiddleDown if self.is_outside(Pointer::Mouse) => {
                self.dismiss_around(Pointer::Mouse);
                (true, None)
            }
            Event::Down(pointer) | Event::DownAgain(pointer, _) if self.is_outside(pointer) => {
                self.dismiss_around(pointer);
                (true, None)
            }
            Event::Scrolled { .. } if self.is_outside(Pointer::Mouse) => (false, None),
            _ if top.popup.kind == PopupKind::Panel => (false, Some(event)),
            Event::Key { key, down, .. } => self.menu_key(top, key, down, event),
            Event::Typed(ref text) if self.writes_in().is_none() => {
                let found = self.go_to_letter(top, &text.to_lowercase());
                (found, None)
            }
            _ => (false, Some(event)),
        }
    }

    fn menu_key(
        &mut self,
        top: Layer,
        key: Key,
        down: bool,
        event: Event,
    ) -> (bool, Option<Event>) {
        let edits = self.writes_in().is_some();
        let step = match key {
            Key::Up => Step::Previous,
            Key::Down => Step::Next,
            Key::Home if !edits => Step::First,
            Key::End if !edits => Step::Last,
            Key::Tab => {
                self.dismiss_menus();
                return (true, None);
            }
            Key::Left | Key::Right if !edits && !self.steps_sideways() => {
                return (down && self.go_beside(top, key == Key::Right), None);
            }
            _ => return (false, Some(event)),
        };
        if down {
            self.go_through(top, step);
        }
        (down, None)
    }

    /// Whether the focused element uses the left and right keys, as a slider in a menu does.
    fn steps_sideways(&self) -> bool {
        self.input.uses_key(Key::Left, &self.targets)
    }

    fn dismiss(&mut self, owner: Id) {
        self.popups.dismiss(owner);
        self.stale = true;
    }

    pub(super) fn has_popups(&self) -> bool {
        !self.layers.is_empty()
    }

    pub(super) fn close_menus(&mut self) {
        self.popups.close_all();
    }

    fn dismiss_menus(&mut self) {
        for index in self.menus() {
            self.dismiss(self.layers[index].popup.owner);
        }
    }

    /// Closes the open menus, and the panels below them that a pointer isn't on.
    fn dismiss_around(&mut self, pointer: Pointer) {
        self.dismiss_menus();
        let position = self.input.position(pointer);
        for index in (0..self.menus().start).rev() {
            let Layer { popup, from, .. } = self.layers[index];
            let is_on_it = position.is_some_and(|at| self.areas[from].contains(at));
            if popup.kind != PopupKind::Panel || is_on_it {
                return;
            }
            self.dismiss(popup.owner);
        }
    }

    /// The open menus that nothing covers, from the first to the one opened last.
    fn menus(&self) -> std::ops::Range<usize> {
        let is_below = |layer: &Layer| layer.popup.kind != PopupKind::Menu;
        let first = self.layers.iter().rposition(is_below);
        first.map_or(0, |index| index + 1)..self.layers.len()
    }

    /// Whether a pointer is on nothing that an open menu or panel leaves to be used.
    fn is_outside(&self, pointer: Pointer) -> bool {
        let Some(position) = self.input.position(pointer) else {
            return true;
        };
        let menus = self.menus();
        let layers = if menus.is_empty() {
            self.layers.len().saturating_sub(1)..self.layers.len()
        } else {
            menus
        };
        let inside = layers.into_iter().any(|index| {
            let node = self.layers[index].from;
            self.areas[node].contains(position)
        });
        !inside && self.input.target_at(pointer, &self.targets).is_none()
    }

    /// What the keyboard is on in a menu. It lights up as under the mouse, without a ring.
    pub(super) fn picked(&self) -> Option<Id> {
        let focus = self.input.visible_focus()?;
        let target = self.targets.iter().find(|target| target.id == focus)?;
        let menus = &self.layers[self.menus()];
        let in_menu = menus
            .iter()
            .any(|layer| Some(layer.popup.owner) == target.layer);
        (in_menu && target.sense == Sense::Click).then_some(focus)
    }

    fn items(&self, layer: Layer) -> Vec<&Target> {
        let inside = |target: &&Target| target.layer == Some(layer.popup.owner);
        self.targets.iter().filter(inside).collect()
    }

    /// Moves the keyboard through the things in a menu.
    fn go_through(&mut self, layer: Layer, step: Step) {
        let items = self.items(layer);
        if items.is_empty() {
            return;
        }
        let start = self.input.focus().or(self.input.hovered(&self.targets));
        let now = items.iter().position(|item| Some(item.id) == start);
        let last = items.len() - 1;
        let next = match (step, now) {
            (Step::First, _) | (Step::Next, None) => 0,
            (Step::Last, _) | (Step::Previous, None) => last,
            (Step::Next, Some(index)) => (index + 1) % items.len(),
            (Step::Previous, Some(index)) => index.checked_sub(1).unwrap_or(last),
        };
        let next = items[next].id;
        self.go_to(next);
    }

    fn go_to(&mut self, id: Id) {
        self.input.focus_on(id, true);
        self.input.rest_mouse();
        self.follow_focus();
    }

    /// Goes to the next thing in a menu that starts with some letters.
    fn go_to_letter(&mut self, layer: Layer, letters: &str) -> bool {
        if letters.trim().is_empty() {
            return false;
        }
        let items = self.items(layer);
        let now = items
            .iter()
            .position(|item| Some(item.id) == self.input.focus())
            .map_or(0, |index| index + 1);
        let starts = |item: &&&Target| {
            let label = &self.tree.nodes[item.node].element.label;
            label.to_lowercase().starts_with(letters)
        };
        let (before, after) = items.split_at(now.min(items.len()));
        let found = after.iter().chain(before).find(starts).map(|item| item.id);
        if let Some(id) = found {
            self.go_to(id);
        }
        found.is_some()
    }

    /// Opens a submenu, leaves one, or goes to the next menu of a row.
    fn go_beside(&mut self, top: Layer, right: bool) -> bool {
        let focus = self.input.focus();
        let opens = focus.is_some_and(|focus| {
            let node = self.tree.nodes.iter().find(|node| node.id == focus);
            node.is_some_and(|node| node.element.name == SUBMENU)
        });
        if right && opens {
            let Some(focus) = focus else { return false };
            self.input.click(focus);
            self.stale = true;
            return true;
        }
        let menus = self.menus();
        if !right && menus.len() > 1 {
            self.dismiss(top.popup.owner);
            return true;
        }
        let first = self.layers[menus.start].popup;
        let Some(bar) = first.bar else { return false };
        let row = self.inside(bar);
        let ids: Vec<Id> = self
            .targets
            .iter()
            .filter(|target| row.contains(&target.node))
            .map(|target| target.id)
            .collect();
        let Some(now) = ids.iter().position(|id| *id == first.owner) else {
            return false;
        };
        let step = if right { 1 } else { ids.len() - 1 };
        self.popups.open(ids[(now + step) % ids.len()], None, &[]);
        self.stale = true;
        true
    }

    /// The nodes of an element and everything in it.
    fn inside(&self, id: Id) -> std::ops::Range<usize> {
        let nodes = &self.tree.nodes;
        let index = nodes.iter().position(|node| node.id == id);
        index.map_or(0..0, |index| index..nodes[index].end)
    }

    /// Opens the menu that the mouse came to in a row of them, and closes submenus it left.
    pub(super) fn follow_mouse(&mut self, before: Option<Point>) {
        let menus = self.menus();
        let (Some(first), Some(hovered)) = (
            self.layers.get(menus.start).map(|layer| layer.popup),
            self.input.hovered(&self.targets),
        ) else {
            return;
        };
        let Some(target) = self.targets.iter().find(|target| target.id == hovered) else {
            return;
        };
        let opens = self.tree.nodes[target.node].element.name == SUBMENU;
        let Some(owner) = target.layer.filter(|_| !menus.is_empty()) else {
            let in_bar = first
                .bar
                .is_some_and(|bar| self.inside(bar).contains(&target.node));
            if in_bar && hovered != first.owner {
                self.popups.open(hovered, None, &[]);
                self.stale = true;
            }
            return;
        };
        let layers = &self.layers[menus];
        let Some(level) = layers.iter().position(|layer| layer.popup.owner == owner) else {
            return;
        };
        let deeper = layers.get(level + 1).copied();
        if deeper
            .is_some_and(|open| open.popup.owner == hovered || self.heads_for(open.from, before))
        {
            return;
        }
        let around: Vec<Id> = layers[..=level]
            .iter()
            .map(|layer| layer.popup.owner)
            .collect();
        if let Some(open) = deeper {
            self.dismiss(open.popup.owner);
        }
        if opens {
            self.popups.open(hovered, None, &around);
            self.stale = true;
        }
    }

    /// Whether the mouse moves towards a submenu, so what it crosses on the way doesn't count.
    fn heads_for(&self, node: usize, before: Option<Point>) -> bool {
        let (Some(before), Some(now)) = (before, self.input.position(Pointer::Mouse)) else {
            return false;
        };
        let toward = self.areas[node].center().x - now.x;
        let across = (now.x - before.x) * toward.signum();
        across > 0.0 && across >= (now.y - before.y).abs() * HEADING
    }

    /// Where a popup goes, given where everything before it is.
    pub(super) fn popup_place(&self, index: usize, popup: Popup) -> Point {
        let window = self
            .viewport
            .map_or_else(Default::default, |view| view.size);
        let from: Option<Area> = match popup.anchor {
            Anchor::Below(id) | Anchor::Beside(id) => {
                let place = self.tree.nodes[..index]
                    .iter()
                    .position(|node| node.id == id);
                place.map(|place| self.resting[place].transform.bounds(self.areas[place]))
            }
            Anchor::At(_) | Anchor::Window => None,
        };
        popup::place(popup.anchor, from, self.areas[index].size(), window)
    }

    /**
        Brings the keyboard and what can be reached up to date with the popups that are open.
        What a popup covers can't be used until it is closed.
    */
    pub(super) fn settle_popups(&mut self) {
        let focus = self.input.focus();
        let before = std::mem::take(&mut self.layers);
        let was_open = |owner: Id| before.iter().find(|layer| layer.popup.owner == owner);
        for (index, node) in self.tree.nodes.iter().enumerate() {
            if let Some(popup) = node.element.popup {
                self.layers.push(Layer {
                    popup,
                    from: index,
                    to: node.end,
                    returns: was_open(popup.owner).map_or(focus, |layer| layer.returns),
                });
            }
        }
        self.confine();
        self.input.forget_missing(&self.targets);
        for closed in before.iter().rev() {
            let is_open = |layer: &Layer| layer.popup.owner == closed.popup.owner;
            if self.input.focus().is_none()
                && !self.layers.iter().any(is_open)
                && let Some(returns) = closed.returns
                && self.targets.iter().any(|target| target.id == returns)
            {
                self.input.focus_on(returns, self.input.shows_focus());
            }
        }
        let opened: Vec<Layer> = self
            .layers
            .iter()
            .filter(|layer| was_open(layer.popup.owner).is_none())
            .copied()
            .collect();
        for layer in opened {
            self.enter(layer);
        }
    }

    /// Gives the keyboard to something that just opened.
    fn enter(&mut self, layer: Layer) {
        let items = self.items(layer);
        let is_on = |target: &&&Target| self.tree.nodes[target.node].element.on == Some(true);
        let shows = self.input.shows_focus();
        let first = match layer.popup.kind {
            PopupKind::Dialog | PopupKind::Panel => items.first(),
            PopupKind::Menu => {
                let on = items.iter().find(is_on);
                on.or(items.first().filter(|_| shows))
            }
        };
        if let Some(id) = first.map(|target| target.id) {
            self.input.focus_on(id, shows);
            self.follow_focus();
        } else {
            self.input.forget_focus();
        }
    }

    /// Takes away everything that open popups cover.
    fn confine(&mut self) {
        self.behind.clear();
        let menus = self.menus();
        if self.layers.is_empty() {
            return;
        }
        let dialog = menus.start.checked_sub(1);
        let bar = self
            .layers
            .get(menus.start)
            .and_then(|layer| layer.popup.bar)
            .map_or(0..0, |bar| self.inside(bar));
        let reachable: Vec<Range<usize>> = if menus.is_empty() {
            let from = dialog.map_or(0, |index| self.layers[index].from);
            std::iter::once(from..self.tree.nodes.len()).collect()
        } else {
            let layers = self.layers[menus].iter();
            layers
                .map(|layer| layer.from..layer.to)
                .chain([bar])
                .collect()
        };
        let (live, behind) = std::mem::take(&mut self.targets)
            .into_iter()
            .partition(|target| reachable.iter().any(|range| range.contains(&target.node)));
        self.targets = live;
        self.behind = behind;
    }

    /// Where the search for something that scrolls starts when nothing has the keyboard.
    pub(super) fn first_reachable(&self) -> usize {
        self.layers.last().map_or(0, |layer| layer.from)
    }

    /// Notes that the user wants the menu of what is under the mouse, or of what has the keyboard.
    pub(super) fn ask_for_menu(&mut self, by_mouse: bool) -> bool {
        let position = self.input.position(Pointer::Mouse).filter(|_| by_mouse);
        let nodes = &self.tree.nodes;
        let under = match position {
            Some(position) => (self.first_reachable()..nodes.len()).rev().find(|&index| {
                let place = &self.resting[index];
                place.is_visible_at(position)
                    && self.areas[index].contains(place.transform.undo(position))
            }),
            None if by_mouse => None,
            None => {
                let focus = self.input.focus();
                nodes.iter().position(|node| Some(node.id) == focus)
            }
        };
        let around = std::iter::successors(under, |&index| nodes[index].parent);
        let Some(index) = around
            .into_iter()
            .find(|&index| nodes[index].element.has_menu && !nodes[index].element.disabled)
        else {
            return false;
        };
        let id = nodes[index].id;
        let at = position.unwrap_or_else(|| {
            let area = self.resting[index].transform.bounds(self.areas[index]);
            Point::new(area.x, area.bottom())
        });
        if by_mouse {
            self.input.hide_focus();
        }
        if let Some((row, at)) = self.row_under_mouse().filter(|_| by_mouse) {
            self.input.click_at(row, at);
        }
        self.input.ask_menu(id, at);
        self.stale = true;
        true
    }

    /// The rows that the mouse is on, and where, so that a menu is about the right one.
    fn row_under_mouse(&self) -> Option<(Id, Point)> {
        let id = self.input.target_at(Pointer::Mouse, &self.targets)?;
        let target = self.targets.iter().find(|target| target.id == id)?;
        let mouse = self.input.position(Pointer::Mouse)?;
        let point = target.transform.undo(mouse);
        let at = Point::new(point.x - target.area.x, point.y - target.area.y);
        (target.sense == Sense::Rows).then_some((id, at))
    }

    /// Whether something lies over the whole window until it is closed.
    pub(super) fn has_dialog(&self) -> bool {
        self.layers
            .iter()
            .any(|layer| layer.popup.kind == PopupKind::Dialog)
    }

    /// Whether an element reacts to clicks, which shows with a hand if it asks for one.
    pub(super) fn cursor_of(&self, target: &Target) -> crate::cursor::Cursor {
        use crate::cursor::Cursor;
        let own = self.tree.nodes[target.node].element.cursor;
        own.unwrap_or(if target.sense.selects() || target.types {
            Cursor::Text
        } else {
            Cursor::Arrow
        })
    }
}
