//! What opens over the window for a while: menus, lists to pick from and dialogs.

use crate::geometry::{Area, Point, Size};
use crate::id::Id;

/// How something that lies over the window behaves.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PopupKind {
    /// A press outside closes it, and the arrow keys go through it.
    Menu,
    /// A press outside closes it too, but otherwise it works like a small window of its own.
    Panel,
    /// Nothing else in the window works until it is closed.
    Dialog,
}

/// Where something opens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Anchor {
    /// Below an element, or above it if there is more room.
    Below(Id),
    /// To the right of an element, or to its left if there is more room.
    Beside(Id),
    /// With its corner at a point of the window.
    At(Point),
    /// Over all of the window.
    Window,
}

/// Makes an element lie over everything that was described before it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Popup {
    /// What it belongs to: the element that opens it, or itself when the app opens it.
    pub owner: Id,
    /// How it behaves.
    pub kind: PopupKind,
    /// Where it opens.
    pub anchor: Anchor,
    /// The row of menus it is one of. The others keep working while it is open.
    pub bar: Option<Id>,
}

/// Space between a popup and what it opens from, and between it and the window's edge.
const GAP: f32 = 4.0;
const MARGIN: f32 = 6.0;

/// Where a popup of this size goes. `from` is the area of what it opens from.
pub(crate) fn place(anchor: Anchor, from: Option<Area>, size: Size, window: Size) -> Point {
    let kept = |start: f32, length: f32, room: f32| {
        start
            .min(room - MARGIN - length)
            .max(MARGIN.min(room - length))
            .max(0.0)
    };
    // The first place if it fits there, or else the other one if that fits.
    let either = |first: f32, other: f32, length: f32, room: f32| {
        let fits = |start: f32| start >= MARGIN && start + length <= room - MARGIN;
        let start = if !fits(first) && fits(other) {
            other
        } else {
            first
        };
        kept(start, length, room)
    };
    match (anchor, from) {
        (Anchor::Window, _) => Point::default(),
        (Anchor::Below(_), Some(from)) => Point::new(
            kept(from.x, size.width, window.width),
            either(
                from.bottom() + GAP,
                from.y - GAP - size.height,
                size.height,
                window.height,
            ),
        ),
        (Anchor::Beside(_), Some(from)) => Point::new(
            either(
                from.right() + GAP,
                from.x - GAP - size.width,
                size.width,
                window.width,
            ),
            kept(from.y - GAP, size.height, window.height),
        ),
        (Anchor::At(point), _) => Point::new(
            either(point.x, point.x - size.width, size.width, window.width),
            either(point.y, point.y - size.height, size.height, window.height),
        ),
        (Anchor::Below(_) | Anchor::Beside(_), None) => Point::new(MARGIN, MARGIN),
    }
}

/// A menu that the user opened.
#[derive(Clone, Copy, Debug)]
struct Opened {
    owner: Id,
    /// Where they asked for it, if that was not on a button.
    at: Option<Point>,
}

/// What is open, from the window outwards.
#[derive(Default)]
pub(crate) struct Popups {
    opened: Vec<Opened>,
    /// What the user closed. The app hears about it when it describes the window next.
    dismissed: Vec<Id>,
    changed: bool,
}

impl Popups {
    pub fn is_open(&self, owner: Id) -> bool {
        self.opened.iter().any(|opened| opened.owner == owner)
    }

    /// Where the user asked for a menu.
    pub fn asked_at(&self, owner: Id) -> Option<Point> {
        self.opened.iter().find(|opened| opened.owner == owner)?.at
    }

    /// Opens a menu. Only the ones it sits `within` stay open beside it.
    pub fn open(&mut self, owner: Id, at: Option<Point>, within: &[Id]) {
        self.opened.retain(|opened| within.contains(&opened.owner));
        self.opened.push(Opened { owner, at });
        self.changed = true;
    }

    /// Closes a menu and everything that was opened from it.
    pub fn close(&mut self, owner: Id) {
        if let Some(index) = self.opened.iter().position(|opened| opened.owner == owner) {
            self.opened.truncate(index);
            self.changed = true;
        }
    }

    pub fn close_all(&mut self) {
        self.changed |= !self.opened.is_empty();
        self.opened.clear();
    }

    /// Closes something for the user.
    pub fn dismiss(&mut self, owner: Id) {
        self.close(owner);
        self.dismissed.push(owner);
        self.changed = true;
    }

    pub fn was_dismissed(&self, owner: Id) -> bool {
        self.dismissed.contains(&owner)
    }

    /// Forgets what the app's code has just seen, and says whether there was anything.
    pub fn finish(&mut self) -> bool {
        self.dismissed.clear();
        std::mem::take(&mut self.changed)
    }

    /// Closes menus whose buttons are gone.
    pub fn forget_missing(&mut self, exists: impl Fn(Id) -> bool) {
        self.opened.retain(|opened| exists(opened.owner));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Size = Size::new(400.0, 300.0);
    const SIZE: Size = Size::new(100.0, 80.0);

    fn below(from: Area) -> Point {
        place(Anchor::Below(Id::ROOT), Some(from), SIZE, WINDOW)
    }

    #[test]
    fn a_menu_opens_below_unless_there_is_no_room() {
        assert_eq!(
            below(Area::new(20.0, 20.0, 60.0, 30.0)),
            Point::new(20.0, 54.0)
        );
        assert_eq!(
            below(Area::new(20.0, 250.0, 60.0, 30.0)),
            Point::new(20.0, 166.0)
        );
    }

    #[test]
    fn a_menu_stays_in_the_window() {
        assert_eq!(below(Area::new(380.0, 20.0, 60.0, 30.0)).x, 294.0);
        let tiny = place(
            Anchor::At(Point::new(5.0, 5.0)),
            None,
            SIZE,
            Size::new(50.0, 40.0),
        );
        assert_eq!(tiny, Point::new(0.0, 0.0));
    }

    #[test]
    fn a_menu_at_the_mouse_opens_away_from_the_edge() {
        let at = place(Anchor::At(Point::new(390.0, 290.0)), None, SIZE, WINDOW);
        assert_eq!(at, Point::new(290.0, 210.0));
    }

    #[test]
    fn opening_another_menu_closes_the_first_but_not_the_one_around_it() {
        let (file, edit, share) = (Id::ROOT.child(1), Id::ROOT.child(2), Id::ROOT.child(3));
        let mut popups = Popups::default();
        popups.open(file, None, &[]);
        popups.open(share, None, &[file]);
        assert!(popups.is_open(file) && popups.is_open(share));
        popups.open(edit, None, &[]);
        assert!(!popups.is_open(file) && !popups.is_open(share) && popups.is_open(edit));
    }
}
