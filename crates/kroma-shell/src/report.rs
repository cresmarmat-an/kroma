//! Tells a developer what the window does, for finding out why nothing shows.

use std::env;
use std::fmt::Display;

/// Set this to anything, and the app writes what it does to the terminal.
const SWITCH: &str = "KROMA_LOG";

/**
    Set this to anything, and the app loses its connection to the GPU every few frames. It has to
    go on as if nothing had happened.
*/
const TROUBLE: &str = "KROMA_LOSE_GPU";
/// So many frames go well in between.
const FRAMES_BETWEEN_TROUBLE: u32 = 20;

pub(crate) struct Report {
    wanted: bool,
    /// How many frames until the next trouble, if somebody wants to see it.
    trouble_in: Option<u32>,
}

impl Report {
    pub fn new() -> Self {
        Self {
            wanted: env::var_os(SWITCH).is_some(),
            trouble_in: env::var_os(TROUBLE).map(|_| FRAMES_BETWEEN_TROUBLE),
        }
    }

    /// Counts a frame. Returns whether the GPU has to be lost now.
    pub fn is_time_for_trouble(&mut self) -> bool {
        let Some(left) = &mut self.trouble_in else {
            return false;
        };
        *left = left.checked_sub(1).unwrap_or(FRAMES_BETWEEN_TROUBLE);
        *left == 0
    }

    /// Writes what `describe` returns, and doesn't even ask for it if nobody wants to know.
    pub fn say<T: Display>(&self, describe: impl FnOnce() -> T) {
        if self.wanted {
            eprintln!("kroma: {}", describe());
        }
    }
}
