//! The big button, which can be put anywhere and swings a little when it is let go.

use kroma::Point;

use crate::layout::{BUTTON, GAP, HEIGHT, HOME, WIDTH};

/// How hard the button is drawn to its place, and how much of its swing is lost.
const PULL: f32 = 130.0;
const DRAG: f32 = 14.0;
/// How far it glides on when it is let go, in seconds of its speed.
const GLIDE: f32 = 0.14;
/// A throw never goes further than this.
const FARTHEST_GLIDE: f32 = 180.0;
/// Let go this close to its home, it goes there by itself.
const NEAR_HOME: f32 = 42.0;
/// How much larger it is while it is held.
const LIFTED: f32 = 1.09;
/// Slower and closer than this, it has arrived.
const ARRIVED: f32 = 0.05;
/// Springs are worked out in steps this long, so they never run away.
const STEP: f32 = 1.0 / 240.0;

#[derive(Clone, Copy, Debug)]
pub struct Buoy {
    middle: Point,
    speed: Point,
    /// Where it goes when nobody holds it.
    aim: Point,
    /// Where the hand is, which may be outside the sheet.
    hand: Option<Point>,
    size: f32,
    growth: f32,
}

impl Buoy {
    pub fn new() -> Self {
        Self {
            middle: HOME,
            speed: Point::default(),
            aim: HOME,
            hand: None,
            size: 1.0,
            growth: 0.0,
        }
    }

    pub fn middle(&self) -> Point {
        self.middle
    }

    pub fn radius(&self) -> f32 {
        BUTTON * self.size
    }

    /// How far it is lifted off the sheet, from 0 to 1.
    pub fn lift(&self) -> f32 {
        ((self.size - 1.0) / (LIFTED - 1.0)).clamp(0.0, 1.0)
    }

    pub fn is_home(&self) -> bool {
        self.aim == HOME
    }

    pub fn go_home(&mut self) {
        self.hand = None;
        self.aim = HOME;
    }

    /// Follows a hand by as far as it moved.
    pub fn follow(&mut self, moved: Point, seconds: f32) {
        if moved == Point::default() && seconds == 0.0 {
            return;
        }
        let hand = self.hand.unwrap_or(self.middle);
        let hand = Point::new(hand.x + moved.x, hand.y + moved.y);
        self.hand = Some(hand);
        let before = self.middle;
        self.middle = kept_inside(hand);
        self.aim = self.middle;
        if seconds > 0.0 {
            // A hand moves in jerks, so its speed is taken over a few frames.
            let share = (seconds * 18.0).min(1.0);
            let toward = |speed: f32, far: f32| speed + (far / seconds - speed) * share;
            self.speed.x = toward(self.speed.x, self.middle.x - before.x);
            self.speed.y = toward(self.speed.y, self.middle.y - before.y);
        }
    }

    /// Goes a little further, as the arrow keys ask.
    pub fn nudge(&mut self, far: Point) {
        self.aim = kept_inside(Point::new(self.aim.x + far.x, self.aim.y + far.y));
    }

    /// The hand let go. `glides` says whether the button may go on by itself.
    pub fn release(&mut self, glides: bool) {
        if self.hand.take().is_none() {
            return;
        }
        let far = self.speed.x.hypot(self.speed.y) * GLIDE;
        let seconds = match glides {
            true => GLIDE * FARTHEST_GLIDE / far.max(FARTHEST_GLIDE),
            false => 0.0,
        };
        let ahead = Point::new(
            self.middle.x + self.speed.x * seconds,
            self.middle.y + self.speed.y * seconds,
        );
        self.aim = kept_inside(ahead);
        if (self.aim.x - HOME.x).hypot(self.aim.y - HOME.y) < NEAR_HOME {
            self.aim = HOME;
        }
    }

    /// Moves on by some time. `held` makes the button larger.
    pub fn run(&mut self, seconds: f32, held: bool) {
        let size = if held { LIFTED } else { 1.0 };
        let steps = (seconds / STEP).ceil().max(1.0);
        let step = seconds / steps;
        for _ in 0..steps as u32 {
            if self.hand.is_none() {
                spring(&mut self.middle.x, &mut self.speed.x, self.aim.x, step);
                spring(&mut self.middle.y, &mut self.speed.y, self.aim.y, step);
            }
            spring(&mut self.size, &mut self.growth, size, step);
        }
        let is_there = (self.middle.x - self.aim.x).hypot(self.middle.y - self.aim.y) < ARRIVED;
        if self.hand.is_none() && is_there && self.speed.x.hypot(self.speed.y) < ARRIVED * PULL {
            (self.middle, self.speed) = (self.aim, Point::default());
        }
        if (self.size - size).abs() < 0.001 && self.growth.abs() < 0.01 {
            (self.size, self.growth) = (size, 0.0);
        }
    }

    /// Puts everything where it is going at once.
    pub fn arrive(&mut self, held: bool) {
        if self.hand.is_none() {
            (self.middle, self.speed) = (self.aim, Point::default());
        }
        (self.size, self.growth) = (if held { LIFTED } else { 1.0 }, 0.0);
    }

    pub fn is_moving(&self) -> bool {
        self.middle != self.aim || self.growth != 0.0 || self.speed != Point::default()
    }
}

fn spring(place: &mut f32, speed: &mut f32, aim: f32, seconds: f32) {
    *speed += ((aim - *place) * PULL - *speed * DRAG) * seconds;
    *place += *speed * seconds;
}

/// The whole button stays on the sheet.
fn kept_inside(place: Point) -> Point {
    let edge = BUTTON + GAP / 2.0;
    Point::new(
        place.x.clamp(edge, WIDTH - edge),
        place.y.clamp(edge, HEIGHT - edge),
    )
}
