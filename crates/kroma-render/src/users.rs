//! Which windows use something that they share.

use std::sync::atomic::{AtomicU64, Ordering};

/// Tells one window from another.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WindowNumber(u64);

impl WindowNumber {
    /// A number that nobody had before.
    pub fn next() -> Self {
        static LAST: AtomicU64 = AtomicU64::new(0);
        Self(LAST.fetch_add(1, Ordering::Relaxed))
    }
}

/// How a window used something.
#[derive(Clone, Copy, Debug)]
struct Use {
    window: WindowNumber,
    /// Whether the frame that is being made uses it too.
    now: bool,
}

/// The windows whose last frame needed something.
#[derive(Clone, Debug, Default)]
pub(crate) struct Users(Vec<Use>);

impl Users {
    pub fn add(&mut self, window: WindowNumber) {
        match self.0.iter_mut().find(|user| user.window == window) {
            Some(user) => user.now = true,
            None => self.0.push(Use { window, now: true }),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Notes that a window needs it no longer. Returns whether another one does.
    pub fn remove(&mut self, window: WindowNumber) -> bool {
        self.0.retain(|user| user.window != window);
        !self.is_empty()
    }

    /// Begins a frame of a window. Returns whether anyone used it until now.
    pub fn start_over(&mut self, window: WindowNumber) -> bool {
        self.0
            .retain_mut(|user| user.window != window || std::mem::take(&mut user.now));
        !self.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn something_stays_while_any_window_needs_it() {
        let (one, other) = (WindowNumber::next(), WindowNumber::next());
        assert_ne!(one, other);
        let mut users = Users::default();
        users.add(one);
        users.add(other);
        // The frames of one window say nothing about the other.
        assert!(users.start_over(one) && users.start_over(one) && users.start_over(one));
        assert!(users.start_over(other), "its last frame used it");
        assert!(!users.start_over(other), "the one after that didn't");
        users.add(one);
        users.add(other);
        assert!(users.remove(one) && !users.remove(other));
    }
}
