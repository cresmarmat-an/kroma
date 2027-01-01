//! Moving content that is larger than the room it has.

use std::rc::Rc;

use crate::geometry::{Area, Point, Size};
use crate::hash::FastMap;
use crate::id::Id;
use crate::input::Pointer;
use crate::look::{Look, scroll_bar_look};
use crate::motion::Spring;

/// The way something scrolls.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Axis {
    /// Left and right.
    Across,
    /// Up and down.
    Down,
}

impl Axis {
    /// The part of a point that lies along this axis.
    pub fn of(self, point: Point) -> f32 {
        match self {
            Self::Across => point.x,
            Self::Down => point.y,
        }
    }

    /// A point that lies this far along the axis.
    pub fn point(self, distance: f32) -> Point {
        match self {
            Self::Across => Point::new(distance, 0.0),
            Self::Down => Point::new(0.0, distance),
        }
    }

    /// Where an area starts and ends along this axis.
    pub(crate) fn span(self, area: Area) -> (f32, f32) {
        match self {
            Self::Across => (area.x, area.right()),
            Self::Down => (area.y, area.bottom()),
        }
    }
}

/// How an element scrolls what is inside it.
#[derive(Clone)]
pub struct Scrolling {
    /// The way it scrolls.
    pub axis: Axis,
    /// Whether it stays at the end when something is added there, as a log does.
    pub follows_end: bool,
    /// How long its own text is. The layout finds that out, for text that scrolls.
    pub text_length: f32,
    /// Draws the handle. The area is where the handle is, and the value is how far it moved.
    pub bar: Rc<dyn Look>,
}

impl Scrolling {
    /// Scrolls this way, with the usual handle.
    pub fn new(axis: Axis) -> Self {
        Self {
            axis,
            follows_end: false,
            text_length: 0.0,
            bar: Rc::new(scroll_bar_look),
        }
    }
}

/// What an app or a caret wants to see of something that scrolls.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Want {
    /// A stretch of the content along its axis, in logical pixels from where it starts.
    Stretch(f32, f32),
    /// This far from the start, across and down.
    Place(Point),
}

/// The other way in which a text with long lines scrolls, as if it were an element of its own.
pub(crate) fn across_of(id: Id) -> Id {
    id.child("across")
}

/// An element that scrolls, as the last layout left it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Room {
    pub axis: Axis,
    /// Where the element is, in the layout.
    pub view: Area,
    /// How far its content sticks out past the end.
    pub most: f32,
    pub follows_end: bool,
    /// What the handle leaves free at its end, for one that goes the other way.
    pub corner: f32,
}

/// The handle never gets shorter than this, or nobody could grab it.
const SHORTEST_HANDLE: f32 = 28.0;
/// Space around the handle.
const HANDLE_MARGIN: f32 = 2.0;
const HANDLE_WIDTH: f32 = 6.0;
/// What two handles of one element leave free where they would meet.
pub(crate) const HANDLE_CORNER: f32 = HANDLE_WIDTH + HANDLE_MARGIN;
/// The mouse can grab the handle from this far away from the edge.
const GRAB_WIDTH: f32 = 14.0;

/// Slower than this, a coasting list has stopped. In logical pixels per second.
const SLOWEST: f32 = 12.0;
/// A coasting list loses two thirds of its speed in this many seconds.
const COAST: f32 = 0.35;
/// How much a new measurement counts for the speed of a finger.
const NEWEST_SPEED: f32 = 0.6;
/// A finger has to move this far before it scrolls. Less is a shaky tap.
const FINGER_SLOP: f32 = 8.0;
/// Space kept around an element that is scrolled into view.
const REVEAL_MARGIN: f32 = 12.0;

/// Where one element is scrolled to.
#[derive(Clone, Copy, Debug)]
struct Scroll {
    room: Room,
    position: Spring,
    /// Where the spring is going, or where it is when a finger holds it.
    goal: f32,
    /// Logical pixels per second, while coasting or under a finger.
    speed: f32,
    held: bool,
    /// How far a finger moved it since the last frame.
    pulled: f32,
    bar: Spring,
    used: bool,
    /// The position that was drawn last.
    shown: f32,
}

impl Scroll {
    fn new(room: Room) -> Self {
        let start = if room.follows_end { room.most } else { 0.0 };
        Self {
            room,
            position: Spring::resting(start),
            goal: start,
            speed: 0.0,
            held: false,
            pulled: 0.0,
            bar: Spring::resting(0.0),
            used: true,
            shown: start,
        }
    }

    /// Goes there at once.
    fn jump(&mut self, goal: f32) {
        self.goal = goal.clamp(0.0, self.room.most);
        self.position = Spring::resting(self.goal);
    }

    /// Goes there smoothly.
    fn glide(&mut self, goal: f32) {
        self.speed = 0.0;
        self.goal = goal.clamp(0.0, self.room.most);
        self.position.aim(self.goal);
    }

    fn has_room(&self, distance: f32) -> bool {
        if distance < 0.0 {
            self.goal > 0.0
        } else {
            self.goal < self.room.most
        }
    }

    /// The handle, in the layout. Nothing when everything fits.
    fn handle(&self) -> Option<Area> {
        let Room {
            axis, view, most, ..
        } = self.room;
        if most <= 0.0 {
            return None;
        }
        let (start, end) = axis.span(view);
        let track = self.track();
        let length = (track * (end - start) / (end - start + most))
            .max(SHORTEST_HANDLE)
            .min(track);
        let at = start + HANDLE_MARGIN + (track - length) * self.position.value() / most;
        let beside = HANDLE_WIDTH + HANDLE_MARGIN;
        Some(match axis {
            Axis::Down => Area::new(view.right() - beside, at, HANDLE_WIDTH, length),
            Axis::Across => Area::new(at, view.bottom() - beside, length, HANDLE_WIDTH),
        })
    }

    /// How long the way of the handle is, with the handle.
    fn track(&self) -> f32 {
        let (start, end) = self.room.axis.span(self.room.view);
        (end - start - HANDLE_MARGIN * 2.0 - self.room.corner).max(0.0)
    }

    /// How far the content moves when the handle moves by one pixel.
    fn pixels_per_handle_pixel(&self) -> f32 {
        let length = self.handle().map_or(0.0, |handle| {
            let (start, end) = self.room.axis.span(handle);
            end - start
        });
        self.room.most / (self.track() - length).max(1.0)
    }

    fn advance(&mut self, seconds: f32, duration: f32) -> bool {
        if self.held {
            let speed = if seconds > 0.0 {
                self.pulled / seconds
            } else {
                0.0
            };
            self.speed += (speed - self.speed) * NEWEST_SPEED;
            self.pulled = 0.0;
            // Frames go on while the finger rests, so an old speed doesn't throw the list later.
            return self.speed.abs() > SLOWEST;
        }
        if self.speed != 0.0 {
            let decay = (-seconds / COAST).exp();
            // The distance is the sum of the falling speed, whatever the frame rate.
            self.jump(self.goal + self.speed * COAST * (1.0 - decay));
            self.speed *= decay;
            let at_an_end = !self.has_room(self.speed);
            if self.speed.abs() < SLOWEST || at_an_end || duration <= 0.0 {
                self.speed = 0.0;
            }
        }
        if self.position.is_moving() {
            self.position.advance(seconds, duration);
        }
        self.speed != 0.0 || self.position.is_moving()
    }
}

/// What a pointer is doing to a scrolling element.
#[derive(Clone, Copy, Debug)]
enum Grip {
    /// A finger is down, and may still turn out to be tapping.
    Waiting { from: Point, last: Point },
    /// A finger pulls the content.
    Pulling { id: Id, last: Point },
    /// The mouse holds the handle.
    Handle { id: Id, last: Point },
}

/// Every element that scrolls, and the pointers that scroll them.
#[derive(Default)]
pub(crate) struct Scrolls {
    entries: FastMap<Id, Scroll>,
    grips: FastMap<Pointer, Grip>,
}

impl Scrolls {
    /// How far an element is scrolled.
    pub fn position(&self, id: Id) -> f32 {
        self.entries
            .get(&id)
            .map_or(0.0, |scroll| scroll.position.value())
    }

    /// How long the element is along the way it scrolls.
    pub fn view_length(&self, id: Id) -> Option<f32> {
        let room = self.entries.get(&id)?.room;
        let (start, end) = room.axis.span(room.view);
        Some(end - start)
    }

    /**
        How much of the element can be on screen at once. A list in a box without a height is as
        tall as all its rows, and before the first layout nobody knows, so the window decides then.
    */
    pub fn visible_length(&self, id: Id, window: Size) -> f32 {
        let longest = window.width.max(window.height);
        self.view_length(id)
            .map_or(longest, |length| length.min(longest))
    }

    pub fn room(&self, id: Id) -> Option<Room> {
        self.entries.get(&id).map(|scroll| scroll.room)
    }

    /// The handle of an element, and how far the mouse is into grabbing it.
    pub fn handle(&self, id: Id) -> Option<(Area, f32)> {
        let scroll = self.entries.get(&id)?;
        scroll.handle().map(|area| (area, scroll.bar.value()))
    }

    /// Whether anything moved since the last call.
    pub fn take_moved(&mut self) -> bool {
        let mut moved = false;
        for scroll in self.entries.values_mut() {
            let position = scroll.position.value();
            moved |= std::mem::replace(&mut scroll.shown, position) != position;
        }
        moved
    }

    /// Takes over what a new layout says about an element.
    pub fn update(&mut self, id: Id, room: Room) {
        let Some(scroll) = self.entries.get_mut(&id) else {
            self.entries.insert(id, Scroll::new(room));
            return;
        };
        let was_at_end = scroll.goal >= scroll.room.most;
        scroll.used = true;
        scroll.room = room;
        if room.follows_end && was_at_end {
            scroll.jump(room.most);
        } else if scroll.goal > room.most {
            scroll.speed = 0.0;
            scroll.jump(room.most);
        }
    }

    /// Forgets elements that no layout mentioned since the last call.
    pub fn forget_missing(&mut self) {
        self.entries
            .retain(|_, scroll| std::mem::take(&mut scroll.used));
        let entries = &self.entries;
        self.grips.retain(|_, grip| match grip {
            Grip::Waiting { .. } => true,
            Grip::Pulling { id, .. } | Grip::Handle { id, .. } => entries.contains_key(id),
        });
    }

    /**
        Scrolls the first of some elements that has room left, from the inside out. A wheel glides,
        and a touchpad is already smooth. Returns whether anything moved.
    */
    pub fn scroll(&mut self, inside_out: &[Id], distance: Point, smooth: bool) -> bool {
        for &id in inside_out {
            if self.scroll_one(id, distance, smooth) {
                // A touchpad moves a text with long lines both ways at once.
                self.scroll_one(across_of(id), distance, smooth);
                return true;
            }
        }
        false
    }

    fn scroll_one(&mut self, id: Id, distance: Point, smooth: bool) -> bool {
        let Some(scroll) = self.entries.get_mut(&id) else {
            return false;
        };
        let along = scroll.room.axis.of(distance);
        if along == 0.0 || !scroll.has_room(along) {
            return false;
        }
        if smooth {
            scroll.speed = 0.0;
            scroll.jump(scroll.goal + along);
        } else {
            scroll.glide(scroll.goal + along);
        }
        true
    }

    /// Scrolls so that an area of the layout shows. Returns whether anything moved.
    pub fn reveal(&mut self, id: Id, area: Area) -> bool {
        let Some(scroll) = self.entries.get_mut(&id) else {
            return false;
        };
        let (start, end) = scroll.room.axis.span(scroll.room.view);
        let (first, last) = scroll.room.axis.span(area);
        let (lowest, highest) = (last + REVEAL_MARGIN - end, first - REVEAL_MARGIN - start);
        // Something longer than the view shows its beginning.
        let goal = scroll.goal.max(lowest).min(highest);
        let goal = goal.clamp(0.0, scroll.room.most);
        let moves = goal != scroll.goal;
        if moves {
            scroll.glide(goal);
        }
        moves
    }

    /// Scrolls so that a stretch of the content shows, measured from where the content starts.
    pub fn show(&mut self, id: Id, from: f32, to: f32) {
        let Some(scroll) = self.entries.get_mut(&id) else {
            return;
        };
        let (start, end) = scroll.room.axis.span(scroll.room.view);
        let goal = scroll.goal.max(to - (end - start)).min(from);
        let goal = goal.clamp(0.0, scroll.room.most);
        if goal != scroll.goal {
            scroll.glide(goal);
        }
    }

    /// Goes to a place at once, as far as there is one.
    pub fn jump(&mut self, id: Id, distance: f32) {
        if let Some(scroll) = self.entries.get_mut(&id) {
            scroll.speed = 0.0;
            scroll.jump(distance);
        }
    }

    /// Scrolls to one of the ends. Returns whether anything moved.
    pub fn go_to(&mut self, id: Id, end: bool) -> bool {
        let Some(scroll) = self.entries.get_mut(&id) else {
            return false;
        };
        let goal = if end { scroll.room.most } else { 0.0 };
        let moves = scroll.goal != goal;
        scroll.glide(goal);
        moves
    }

    /// The mouse went down. Returns whether it took hold of a handle.
    pub fn grab_handle(&mut self, inside_out: &[(Id, Point)], pointer: Pointer) -> bool {
        for &(id, point) in inside_out {
            let Some(scroll) = self.entries.get_mut(&id) else {
                continue;
            };
            let Some(handle) = scroll.handle() else {
                continue;
            };
            let Room { axis, view, .. } = scroll.room;
            let on_track = match axis {
                Axis::Down => point.x >= view.right() - GRAB_WIDTH,
                Axis::Across => point.y >= view.bottom() - GRAB_WIDTH,
            };
            if !on_track {
                continue;
            }
            let (start, end) = axis.span(handle);
            let at = axis.of(point);
            if at < start || at > end {
                // Beside the handle, the handle comes to the mouse.
                let middle = f32::midpoint(start, end);
                let distance = (at - middle) * scroll.pixels_per_handle_pixel();
                scroll.jump(scroll.goal + distance);
            }
            scroll.speed = 0.0;
            self.grips.insert(pointer, Grip::Handle { id, last: point });
            return true;
        }
        false
    }

    /// A finger went down on the window. Whatever coasts under it stops.
    pub fn touch(&mut self, inside_out: &[Id], pointer: Pointer, position: Point) {
        for id in inside_out {
            if let Some(scroll) = self.entries.get_mut(id) {
                scroll.speed = 0.0;
            }
        }
        let grip = Grip::Waiting {
            from: position,
            last: position,
        };
        self.grips.insert(pointer, grip);
    }

    /**
        A pointer moved. `point_in` says where that is in the layout of an element. Returns what
        that means for whatever else the pointer is doing.
    */
    pub fn moved(
        &mut self,
        pointer: Pointer,
        position: Point,
        inside_out: &[Id],
        point_in: impl Fn(Id, Point) -> Point,
    ) -> Pull {
        let Some(grip) = self.grips.get_mut(&pointer) else {
            return Pull::Nothing;
        };
        match *grip {
            Grip::Waiting { from, last } => {
                *grip = Grip::Waiting {
                    from,
                    last: position,
                };
                let found = inside_out.iter().find_map(|&id| {
                    let scroll = self.entries.get(&id)?;
                    let axis = scroll.room.axis;
                    let (start, now) = (point_in(id, from), point_in(id, position));
                    let moved = Point::new(now.x - start.x, now.y - start.y);
                    let along = axis.of(moved).abs();
                    let beside = (moved.x.abs() + moved.y.abs()) - along;
                    let pulls = along > FINGER_SLOP && along > beside && scroll.room.most > 0.0;
                    pulls.then_some(id)
                });
                let Some(id) = found else {
                    return Pull::Nothing;
                };
                *grip = Grip::Pulling { id, last };
                if let Some(scroll) = self.entries.get_mut(&id) {
                    scroll.held = true;
                    scroll.speed = 0.0;
                }
                self.pull(pointer, position, point_in);
                Pull::Started
            }
            Grip::Pulling { .. } | Grip::Handle { .. } => {
                self.pull(pointer, position, point_in);
                Pull::GoesOn
            }
        }
    }

    fn pull(&mut self, pointer: Pointer, position: Point, point_in: impl Fn(Id, Point) -> Point) {
        match self.grips.get_mut(&pointer) {
            Some(Grip::Pulling { id, last }) => {
                let before = point_in(*id, std::mem::replace(last, position));
                let now = point_in(*id, position);
                if let Some(scroll) = self.entries.get_mut(id) {
                    let axis = scroll.room.axis;
                    // The content follows the finger, so it goes the other way.
                    let distance = axis.of(before) - axis.of(now);
                    scroll.pulled += distance;
                    scroll.jump(scroll.goal + distance);
                }
            }
            Some(Grip::Handle { id, last }) => {
                let now = point_in(*id, position);
                let before = std::mem::replace(last, now);
                if let Some(scroll) = self.entries.get_mut(id) {
                    let axis = scroll.room.axis;
                    let distance = axis.of(now) - axis.of(before);
                    let factor = scroll.pixels_per_handle_pixel();
                    scroll.jump(scroll.goal + distance * factor);
                }
            }
            Some(Grip::Waiting { .. }) | None => {}
        }
    }

    /// A pointer let go. Returns whether it was scrolling.
    pub fn release(&mut self, pointer: Pointer) -> bool {
        match self.grips.remove(&pointer) {
            Some(Grip::Pulling { id, .. }) => {
                if let Some(scroll) = self.entries.get_mut(&id) {
                    scroll.held = false;
                }
                true
            }
            Some(Grip::Handle { .. }) => true,
            Some(Grip::Waiting { .. }) | None => false,
        }
    }

    /// Whether the mouse holds an element's handle.
    pub fn holds_handle(&self, wanted: Id) -> bool {
        self.grips
            .values()
            .any(|grip| matches!(grip, Grip::Handle { id, .. } if *id == wanted))
    }

    /**
        Moves everything on. `over_handle` is the element whose handle the mouse is near. Returns
        whether anything will move in the next frame too.
    */
    pub fn advance(&mut self, seconds: f32, duration: f32, over_handle: Option<Id>) -> bool {
        let mut moving = false;
        for (id, scroll) in &mut self.entries {
            moving |= scroll.advance(seconds, duration);
            let near = over_handle == Some(*id);
            scroll.bar.aim(if near { 1.0 } else { 0.0 });
            if scroll.bar.is_moving() {
                scroll.bar.advance(seconds, duration);
                moving |= scroll.bar.is_moving();
            }
        }
        moving
    }

    /// The element whose handle a point is close enough to grab.
    pub fn near_handle(&self, inside_out: &[(Id, Point)]) -> Option<Id> {
        let held = self.grips.values().find_map(|grip| match grip {
            Grip::Handle { id, .. } => Some(*id),
            _ => None,
        });
        held.or_else(|| {
            inside_out.iter().find_map(|&(id, point)| {
                let scroll = self.entries.get(&id)?;
                let handle = scroll.handle()?;
                let near = handle.grow(GRAB_WIDTH - HANDLE_WIDTH).contains(point);
                near.then_some(id)
            })
        })
    }
}

/// What a moving pointer does to scrolling elements.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Pull {
    /// Nothing. It is free for others.
    Nothing,
    /// It just turned out to be scrolling, so it isn't pressing anything after all.
    Started,
    /// It is still scrolling.
    GoesOn,
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;
    const FINGER: Pointer = Pointer::Finger(1);

    fn id(number: u64) -> Id {
        Id::ROOT.child(number)
    }

    fn room(most: f32) -> Room {
        Room {
            axis: Axis::Down,
            view: Area::new(0.0, 0.0, 100.0, 200.0),
            most,
            follows_end: false,
            corner: 0.0,
        }
    }

    fn one(most: f32) -> Scrolls {
        let mut scrolls = Scrolls::default();
        scrolls.update(id(1), room(most));
        scrolls
    }

    fn settle(scrolls: &mut Scrolls) -> f32 {
        for _ in 0..600 {
            if !scrolls.advance(FRAME, 0.18, None) {
                break;
            }
        }
        scrolls.position(id(1))
    }

    fn here(_: Id, point: Point) -> Point {
        point
    }

    #[test]
    fn a_wheel_glides_and_stops_at_the_ends() {
        let mut scrolls = one(300.0);
        assert!(scrolls.scroll(&[id(1)], Point::new(0.0, 100.0), false));
        scrolls.advance(FRAME, 0.18, None);
        let soon = scrolls.position(id(1));
        assert!(soon > 0.0 && soon < 100.0);
        assert_eq!(settle(&mut scrolls), 100.0);
        scrolls.scroll(&[id(1)], Point::new(0.0, 900.0), false);
        assert_eq!(settle(&mut scrolls), 300.0);
        assert!(!scrolls.scroll(&[id(1)], Point::new(0.0, 1.0), false));
    }

    #[test]
    fn an_inner_list_at_its_end_passes_the_wheel_on() {
        let mut scrolls = one(300.0);
        scrolls.update(id(2), room(50.0));
        let inside_out = [id(2), id(1)];
        scrolls.scroll(&inside_out, Point::new(0.0, 50.0), true);
        assert_eq!(
            (scrolls.position(id(2)), scrolls.position(id(1))),
            (50.0, 0.0)
        );
        scrolls.scroll(&inside_out, Point::new(0.0, 50.0), true);
        assert_eq!(
            (scrolls.position(id(2)), scrolls.position(id(1))),
            (50.0, 50.0)
        );
    }

    #[test]
    fn a_finger_pulls_only_after_it_clearly_moves() {
        let mut scrolls = one(300.0);
        scrolls.touch(&[id(1)], FINGER, Point::new(50.0, 100.0));
        let mut to = |x: f32, y: f32| scrolls.moved(FINGER, Point::new(x, y), &[id(1)], here);
        assert_eq!(to(50.0, 96.0), Pull::Nothing);
        assert_eq!(to(50.0, 80.0), Pull::Started);
        assert_eq!(to(50.0, 60.0), Pull::GoesOn);
        assert_eq!(scrolls.position(id(1)), 36.0);
        assert!(scrolls.release(FINGER));
    }

    #[test]
    fn a_finger_that_moves_across_is_left_alone() {
        let mut scrolls = one(300.0);
        scrolls.touch(&[id(1)], FINGER, Point::new(50.0, 100.0));
        let pull = scrolls.moved(FINGER, Point::new(90.0, 110.0), &[id(1)], here);
        assert_eq!(pull, Pull::Nothing);
    }

    #[test]
    fn a_thrown_list_coasts_and_a_held_one_does_not() {
        let throw = |rest: bool| {
            let mut scrolls = one(5000.0);
            scrolls.touch(&[id(1)], FINGER, Point::new(50.0, 190.0));
            for step in 1..=10 {
                let y = 190.0 - step as f32 * 15.0;
                scrolls.moved(FINGER, Point::new(50.0, y), &[id(1)], here);
                scrolls.advance(FRAME, 0.18, None);
            }
            if rest {
                while scrolls.advance(FRAME, 0.18, None) {}
            }
            let let_go_at = scrolls.position(id(1));
            scrolls.release(FINGER);
            settle(&mut scrolls) - let_go_at
        };
        assert!(throw(false) > 100.0);
        assert!(throw(true) < 5.0);
    }

    #[test]
    fn a_log_stays_at_its_end_until_somebody_scrolls_up() {
        let log = |most: f32| Room {
            follows_end: true,
            ..room(most)
        };
        let mut scrolls = Scrolls::default();
        scrolls.update(id(1), log(100.0));
        assert_eq!(scrolls.position(id(1)), 100.0);
        scrolls.update(id(1), log(150.0));
        assert_eq!(scrolls.position(id(1)), 150.0);
        scrolls.scroll(&[id(1)], Point::new(0.0, -50.0), true);
        scrolls.update(id(1), log(400.0));
        assert_eq!(scrolls.position(id(1)), 100.0);
    }

    #[test]
    fn the_handle_reaches_both_ends_with_the_mouse() {
        let mut scrolls = one(1800.0);
        let (handle, _) = scrolls.handle(id(1)).expect("there is more to see");
        assert_eq!(handle.y, HANDLE_MARGIN);
        assert!(handle.height >= SHORTEST_HANDLE);
        let grab = handle.center();
        assert!(scrolls.grab_handle(&[(id(1), grab)], Pointer::Mouse));
        let bottom = Point::new(grab.x, 500.0);
        scrolls.moved(Pointer::Mouse, bottom, &[id(1)], here);
        assert_eq!(scrolls.position(id(1)), 1800.0);
        assert!(scrolls.release(Pointer::Mouse));
    }

    #[test]
    fn revealing_moves_no_further_than_needed() {
        let mut scrolls = one(300.0);
        assert!(!scrolls.reveal(id(1), Area::new(0.0, 50.0, 10.0, 20.0)));
        assert!(scrolls.reveal(id(1), Area::new(0.0, 250.0, 10.0, 20.0)));
        assert_eq!(settle(&mut scrolls), 270.0 + REVEAL_MARGIN - 200.0);
        assert!(scrolls.reveal(id(1), Area::new(0.0, 0.0, 10.0, 20.0)));
        assert_eq!(settle(&mut scrolls), 0.0);
    }

    #[test]
    fn everything_that_fits_has_no_handle() {
        assert!(one(0.0).handle(id(1)).is_none());
    }
}
