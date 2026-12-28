//! Things that the user drags from one place and drops on another.

use std::any::{Any, TypeId};
use std::rc::Rc;

use super::tips::{self, Words};
use super::{Brush, Engine, Viewport};
use crate::geometry::{Area, Point};
use crate::id::Id;
use crate::input::{Event, Key, Pointer, SHAKE};
use crate::popup::PopupKind;

/// What is on its way.
pub(crate) struct Carry {
    pub from: Id,
    /// What it stands for. The app's code hands it over once it has begun.
    pub payload: Option<Rc<dyn Any>>,
    /// What it would land on now, and where on it.
    pub over: Option<(Id, Point)>,
}

/// What has just been dropped.
#[derive(Clone)]
pub(crate) struct Landed {
    pub on: Id,
    pub at: Point,
    pub payload: Rc<dyn Any>,
}

/// How far below the mouse the name of what it carries shows.
const BELOW_MOUSE: f32 = 16.0;

impl Engine {
    /// Follows the mouse while it carries something. Returns whether that needs a new frame, and
    /// what is left for all others.
    pub(super) fn carry_with(&mut self, event: Event) -> (bool, Option<Event>) {
        if self.carry.is_none() {
            let begins = matches!(event, Event::Moved(Pointer::Mouse, to) if self.lifts(to));
            if !begins {
                return (false, Some(event));
            }
        }
        match event {
            Event::Moved(Pointer::Mouse, to) => {
                self.find_landing(Some(to));
                self.stale = true;
                (true, Some(event))
            }
            Event::Up(Pointer::Mouse) => {
                let carry = self.carry.take();
                self.news.landed = carry.and_then(|carry| {
                    let (on, at) = carry.over?;
                    let payload = carry.payload?;
                    Some(Landed { on, at, payload })
                });
                self.put_down();
                (true, Some(event))
            }
            Event::Left(Pointer::Mouse) => {
                self.find_landing(None);
                self.stale = true;
                (true, Some(event))
            }
            Event::Key {
                key: Key::Escape,
                down,
                ..
            } => {
                if down {
                    self.put_down();
                }
                (down, None)
            }
            Event::Blurred => {
                self.put_down();
                (true, Some(event))
            }
            event => (false, Some(event)),
        }
    }

    fn put_down(&mut self) {
        self.carry = None;
        self.input.set_carrying(false);
        self.stale = true;
    }

    /// Whether the mouse has just moved something far enough to take it along.
    fn lifts(&mut self, to: Point) -> bool {
        let Some((id, start)) = self.input.pressed_at(Pointer::Mouse) else {
            return false;
        };
        let node = self.tree.nodes.iter().find(|node| node.id == id);
        let far = (to.x - start.x).hypot(to.y - start.y) >= SHAKE;
        if !far || node.is_none_or(|node| !node.element.carries) {
            return false;
        }
        self.input.let_go(Pointer::Mouse);
        self.input.set_carrying(true);
        self.carry = Some(Carry {
            from: id,
            payload: None,
            over: None,
        });
        true
    }

    /// Finds what the mouse would drop something on. Returns whether that is somewhere else now.
    pub(super) fn find_landing(&mut self, mouse: Option<Point>) -> bool {
        let Some(carry) = &self.carry else {
            return false;
        };
        let kind = carry.payload.as_ref().map(|payload| (**payload).type_id());
        let over = kind
            .zip(mouse)
            .and_then(|(kind, mouse)| self.landing_at(kind, mouse));
        let differs = carry.over != over;
        if let Some(carry) = &mut self.carry {
            carry.over = over;
        }
        differs
    }

    /// The last thing drawn at a point that takes this kind of payload.
    fn landing_at(&self, kind: TypeId, mouse: Point) -> Option<(Id, Point)> {
        let nodes = self.tree.nodes.iter().zip(&self.areas).zip(&self.resting);
        for ((node, area), place) in nodes.rev() {
            let point = place.transform.undo(mouse);
            let shows = place
                .clip
                .is_none_or(|clip| clip.area.contains(clip.transform.undo(mouse)));
            let is_on_it = shows && area.contains(point);
            let element = &node.element;
            if is_on_it && element.accepts == Some(kind) && !element.disabled {
                return Some((node.id, Point::new(point.x - area.x, point.y - area.y)));
            }
            // Everything before an open popup lies behind it.
            let popup = element.popup;
            if popup.is_some_and(|popup| is_on_it || popup.kind == PopupKind::Dialog) {
                return None;
            }
        }
        None
    }

    /// Brings what is under the mouse up to date after a new layout.
    pub(super) fn settle_carry(&mut self) -> bool {
        self.find_landing(self.input.position(Pointer::Mouse))
    }

    pub(super) fn carried_node(&self) -> Option<(usize, Point)> {
        let from = self.carry.as_ref()?.from;
        let index = self.tree.nodes.iter().position(|node| node.id == from)?;
        Some((index, self.input.position(Pointer::Mouse)?))
    }
}

/// Shows the name of what is carried below the mouse.
pub(super) fn paint(brush: &mut Brush, node: &crate::element::Node, mouse: Point, view: Viewport) {
    let words = Words {
        text: &node.element.label,
        at: Area::new(mouse.x, mouse.y, 0.0, BELOW_MOUSE),
        opacity: 1.0,
    };
    if !words.text.is_empty() {
        tips::paint_words(brush, node, words, view);
    }
}
