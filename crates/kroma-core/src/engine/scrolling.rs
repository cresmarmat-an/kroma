//! What scrolling means for the elements of a window.

use super::{Engine, Place, State};
use crate::element::{Node, Tree};
use crate::geometry::{Area, Point, Size};
use crate::id::Id;
use crate::input::{Event, Key, Pointer};
use crate::paint::Painter;
use crate::scroll::{Axis, HANDLE_CORNER, Pull, Room, Scrolling, Scrolls, across_of};
use crate::semantics::Value;
use crate::style::Style;

/// An arrow key scrolls this far, in logical pixels.
const ARROW_STEP: f32 = 48.0;
/// A page is this share of what shows, so the eye finds something it has already seen.
const PAGE: f32 = 0.9;

impl Engine {
    /**
        Lets scrolling elements react to an event first. Returns whether they need a new frame,
        and what is left for all others.
    */
    pub(super) fn scroll_with(&mut self, event: Event) -> (bool, Option<Event>) {
        match event {
            Event::Scrolled { distance, smooth } => {
                let position = self.input.position(Pointer::Mouse);
                let under = position.map_or_else(Vec::new, |position| self.scrolling_at(position));
                let ids: Vec<Id> = under.iter().map(|(id, _)| *id).collect();
                (self.scrolls.scroll(&ids, distance, smooth), None)
            }
            Event::Down(pointer) | Event::DownAgain(pointer, _) => self.scroll_down(pointer, event),
            Event::Moved(pointer, position) => self.scroll_move(pointer, position, event),
            Event::Up(pointer) | Event::Left(pointer) => {
                let scrolled = self.scrolls.release(pointer);
                let rest = match pointer {
                    // A finger that scrolled is gone now, without having clicked anything.
                    Pointer::Finger(_) if scrolled => Some(Event::Left(pointer)),
                    Pointer::Mouse if scrolled => None,
                    _ => Some(event),
                };
                (scrolled, rest)
            }
            Event::Key { key, down, .. } if !self.input.uses_key(key, &self.targets) => {
                (down && self.scroll_with_key(key), None)
            }
            Event::Reveal(id) => (self.reveal(id), None),
            _ => (false, Some(event)),
        }
    }

    fn scroll_down(&mut self, pointer: Pointer, event: Event) -> (bool, Option<Event>) {
        let Some(position) = self.input.position(pointer) else {
            return (false, Some(event));
        };
        let under = self.scrolling_at(position);
        match pointer {
            Pointer::Mouse => {
                let grabbed = self.scrolls.grab_handle(&under, pointer);
                (grabbed, (!grabbed).then_some(event))
            }
            Pointer::Finger(_) => {
                let ids: Vec<Id> = under.iter().map(|(id, _)| *id).collect();
                self.scrolls.touch(&ids, pointer, position);
                (false, Some(event))
            }
        }
    }

    fn scroll_move(
        &mut self,
        pointer: Pointer,
        position: Point,
        event: Event,
    ) -> (bool, Option<Event>) {
        // A finger on a slider means the slider, even in a list.
        if self.input.drags(pointer, &self.targets) {
            return (false, Some(event));
        }
        let ids: Vec<Id> = match pointer {
            Pointer::Mouse => Vec::new(),
            Pointer::Finger(_) => {
                let under = self.scrolling_at(position);
                under.iter().map(|(id, _)| *id).collect()
            }
        };
        let (tree, resting) = (&self.tree, &self.resting);
        let point_in = |id: Id, point: Point| {
            let scrolls_as = |node: &Node| node.scrolls().any(|own| own == id);
            let index = tree.nodes.iter().position(scrolls_as);
            let place = index.and_then(|index| resting.get(index));
            place.map_or(point, |place| place.transform.undo(point))
        };
        let pull = self.scrolls.moved(pointer, position, &ids, point_in);
        if pull == Pull::Started {
            self.input.let_go(pointer);
        }
        (pull != Pull::Nothing, Some(event))
    }

    /// Scrolls around the focused element, or the first thing that scrolls if there is no focus.
    fn scroll_with_key(&mut self, key: Key) -> bool {
        let nodes = &self.tree.nodes;
        let focused = self
            .input
            .focus()
            .and_then(|focus| nodes.iter().position(|node| node.id == focus));
        let ids: Vec<Id> = match focused {
            Some(index) => self.scrolling_around(index),
            None => nodes[self.first_reachable()..]
                .iter()
                .filter(|node| node.element.scrolling.is_some())
                .map(|node| node.id)
                .take(1)
                .collect(),
        };
        let Some(&nearest) = ids.first() else {
            return false;
        };
        let page = self.scrolls.view_length(nearest).unwrap_or_default() * PAGE;
        let axis = self
            .scrolls
            .room(nearest)
            .map_or(Axis::Down, |room| room.axis);
        let distance = match key {
            Key::Up => Point::new(0.0, -ARROW_STEP),
            Key::Down => Point::new(0.0, ARROW_STEP),
            Key::Left => Point::new(-ARROW_STEP, 0.0),
            Key::Right => Point::new(ARROW_STEP, 0.0),
            Key::PageUp => axis.point(-page),
            Key::PageDown => axis.point(page),
            Key::Home => return self.scrolls.go_to(nearest, false),
            Key::End => return self.scrolls.go_to(nearest, true),
            Key::Tab | Key::Enter | Key::Space | Key::Backspace | Key::Delete | Key::Escape => {
                return false;
            }
        };
        self.scrolls.scroll(&ids, distance, false)
    }

    /// Shows the element that the keyboard or a screen reader just went to.
    pub(super) fn follow_focus(&mut self) -> bool {
        self.input.focus().is_some_and(|focus| self.reveal(focus))
    }

    /// Scrolls everything around an element until it shows.
    fn reveal(&mut self, id: Id) -> bool {
        let Some(index) = self.tree.nodes.iter().position(|node| node.id == id) else {
            return false;
        };
        let area = self.areas[index];
        let mut moved = false;
        for around in self.scrolling_around(index) {
            moved |= self.scrolls.reveal(around, area);
        }
        moved
    }

    /**
        The scrolling elements at a place in the window, from the inside out, and where that is in
        the layout of each.
    */
    fn scrolling_at(&self, position: Point) -> Vec<(Id, Point)> {
        let shows = |index: usize| {
            let place = &self.resting[index];
            let point = place.transform.undo(position);
            place.is_visible_at(position) && self.areas[index].contains(point)
        };
        // The one drawn last lies on top. Only what it sits in scrolls with it.
        let on_top = (0..self.resting.len()).rev().find(|&index| shows(index));
        let mut found = Vec::new();
        let mut next = on_top;
        while let Some(index) = next {
            let node = &self.tree.nodes[index];
            if node.element.scrolling.is_some() && shows(index) {
                let point = self.resting[index].transform.undo(position);
                found.extend(node.scrolls().map(|id| (id, point)));
            }
            next = node.parent;
        }
        found
    }

    /// The scrolling elements around another one, from the inside out.
    fn scrolling_around(&self, index: usize) -> Vec<Id> {
        let nodes = &self.tree.nodes;
        std::iter::successors(nodes[index].parent, |&index| nodes[index].parent)
            .filter(|&index| nodes[index].element.scrolling.is_some())
            .map(|index| nodes[index].id)
            .collect()
    }

    /// Moves scrolling on. Returns whether it goes on in the next frame.
    pub(super) fn advance_scrolls(&mut self, seconds: f32) -> bool {
        let mouse = self.input.position(Pointer::Mouse);
        let under = mouse.map_or_else(Vec::new, |mouse| self.scrolling_at(mouse));
        let near = self.scrolls.near_handle(&under);
        let duration = if self.clock.is_calm {
            0.0
        } else {
            self.theme.motion
        };
        self.scrolls.advance(seconds, duration, near)
    }

    /// Whether the user can see a part of a long list that nobody has described yet.
    pub(super) fn is_past_a_stretch(&self) -> bool {
        let window = self
            .viewport
            .map_or_else(Size::default, |viewport| viewport.size);
        self.stretches.iter().any(|stretch| {
            let position = self.scrolls.position(stretch.id);
            let length = self.scrolls.visible_length(stretch.id, window);
            position < stretch.from.max(0.0) || position + length > stretch.to
        })
    }
}

/// How large a scrolling element and its content came out.
pub(super) fn room(tree: &Tree, areas: &[Area], index: usize, scrolling: &Scrolling) -> Room {
    let node = &tree.nodes[index];
    let view = areas[index];
    let padding = node.padding();
    let own = match scrolling.axis {
        Axis::Across => padding.horizontal() - view.width,
        Axis::Down => padding.vertical() - view.height,
    };
    let (mut child, mut end) = (index + 1, (scrolling.text_length + own).max(0.0));
    while child < node.end {
        end = end.max(match scrolling.axis {
            Axis::Across => areas[child].right() + padding.right - view.right(),
            Axis::Down => areas[child].bottom() + padding.bottom - view.bottom(),
        });
        child = tree.nodes[child].end;
    }
    Room {
        axis: scrolling.axis,
        view,
        most: end,
        follows_end: scrolling.follows_end,
        corner: 0.0,
    }
}

/// How far a text with lines of this length sticks out to the right of its field.
pub(super) fn room_across(node: &Node, view: Area, length: f32) -> Room {
    Room {
        axis: Axis::Across,
        view,
        most: (length + node.padding().horizontal() - view.width).max(0.0),
        follows_end: false,
        corner: HANDLE_CORNER,
    }
}

/// How far the content of an element has moved, in whole physical pixels.
pub(super) fn offset(scrolls: &Scrolls, node: &Node, scale: f32) -> Point {
    let Some(scrolling) = &node.element.scrolling else {
        return Point::default();
    };
    let distance = |id| (scrolls.position(id) * scale).round() / scale;
    let along = scrolling.axis.point(distance(node.id));
    if node.has_long_lines() {
        Point::new(distance(across_of(node.id)), along.y)
    } else {
        along
    }
}

/// Draws the handles of a scrolling element, if there is more than fits.
pub(super) fn draw_handles(scrolls: &Scrolls, node: &Node, paint: &mut Painter) {
    for id in node.scrolls() {
        draw_handle(scrolls, node, id, paint);
    }
}

fn draw_handle(scrolls: &Scrolls, node: &Node, id: Id, paint: &mut Painter) {
    let (Some(scrolling), Some((area, near))) = (&node.element.scrolling, scrolls.handle(id))
    else {
        return;
    };
    let theme = &node.theme;
    let default = Style::new().fill(theme.text_quiet.alpha(0.55));
    let held = scrolls.holds_handle(id);
    let style = theme.style_of("scroll_bar").over(default).resolve(
        near,
        if held { 1.0 } else { 0.0 },
        false,
    );
    let most = scrolls.room(id).map_or(0.0, |room| room.most);
    let state = State {
        area,
        padding: crate::geometry::Insets::default(),
        label: "",
        hovered: near > 0.0,
        pressed: held,
        focused: false,
        field: None,
        caret_shows: false,
        disabled: false,
        on: false,
        value: Some(Value {
            now: scrolls.position(id),
            min: 0.0,
            max: most,
        }),
        hover_amount: near,
        press_amount: if held { 1.0 } else { 0.0 },
        on_amount: 0.0,
        style: &style,
        theme,
    };
    scrolling.bar.draw(paint, &state);
}

impl Place {
    /// Whether nothing around the element cuts it off at this place in the window.
    pub(super) fn is_visible_at(&self, position: Point) -> bool {
        self.clip
            .is_none_or(|clip| clip.area.contains(clip.transform.undo(position)))
    }
}
