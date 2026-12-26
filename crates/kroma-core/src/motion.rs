//! Movement that starts and stops softly.

/// A value that travels to its target like a spring with no bounce.
#[derive(Clone, Copy, Debug)]
pub struct Spring {
    value: f32,
    velocity: f32,
    target: f32,
}

/// Closer than this to the target counts as arrived. It is well under one color step.
const ARRIVED: f32 = 0.001;
/// Longer gaps are treated as this, so a paused window doesn't jump when it wakes.
const LONGEST_STEP: f32 = 0.1;

impl Spring {
    /// A spring at rest.
    pub const fn resting(value: f32) -> Self {
        Self {
            value,
            velocity: 0.0,
            target: value,
        }
    }

    /// Where the spring is now.
    pub fn value(&self) -> f32 {
        self.value
    }

    /// Changes where the spring is heading, keeping its speed.
    pub fn aim(&mut self, target: f32) {
        self.target = target;
    }

    /// Whether the spring still has somewhere to go.
    pub fn is_moving(&self) -> bool {
        self.value != self.target || self.velocity != 0.0
    }

    /**
        Moves forward by `seconds`. `duration` is about how long the whole trip takes. A duration
        of zero jumps straight to the target, which is how reduced motion works.
    */
    pub fn advance(&mut self, seconds: f32, duration: f32) {
        if duration <= 0.0 {
            *self = Self::resting(self.target);
            return;
        }
        // The exact solution of a critically damped spring, so frame rate never changes the path.
        let step = seconds.clamp(0.0, LONGEST_STEP);
        let stiffness = 8.0 / duration;
        let offset = self.value - self.target;
        let decay = (-stiffness * step).exp();
        let slope = self.velocity + stiffness * offset;
        self.value = self.target + (offset + slope * step) * decay;
        self.velocity = (self.velocity - stiffness * slope * step) * decay;
        // Far down a long list, the numbers next to the target are further away than that.
        let near = ARRIVED.max(self.target.abs() * f32::EPSILON * 4.0);
        if (self.value - self.target).abs() < near && self.velocity.abs() < near * stiffness {
            *self = Self::resting(self.target);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_arrives_at_large_numbers() {
        let mut spring = Spring::resting(2_299_000.0);
        spring.aim(1_042_345.0);
        for _ in 0..200 {
            spring.advance(1.0 / 60.0, 0.2);
        }
        assert!(!spring.is_moving());
    }

    #[test]
    fn arrives_and_rests() {
        let mut spring = Spring::resting(0.0);
        spring.aim(1.0);
        for _ in 0..60 {
            spring.advance(1.0 / 60.0, 0.2);
        }
        assert_eq!(spring.value(), 1.0);
        assert!(!spring.is_moving());
    }

    #[test]
    fn never_overshoots() {
        let mut spring = Spring::resting(0.0);
        spring.aim(1.0);
        for _ in 0..100 {
            spring.advance(1.0 / 144.0, 0.3);
            assert!(spring.value() <= 1.0);
        }
    }

    #[test]
    fn path_does_not_depend_on_frame_rate() {
        let (mut slow, mut fast) = (Spring::resting(0.0), Spring::resting(0.0));
        slow.aim(1.0);
        fast.aim(1.0);
        slow.advance(0.04, 0.3);
        for _ in 0..4 {
            fast.advance(0.01, 0.3);
        }
        assert!((slow.value() - fast.value()).abs() < 1e-4);
    }

    #[test]
    fn zero_duration_jumps() {
        let mut spring = Spring::resting(0.0);
        spring.aim(1.0);
        spring.advance(0.016, 0.0);
        assert_eq!(spring.value(), 1.0);
    }
}
