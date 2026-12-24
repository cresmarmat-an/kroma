//! Tells a developer what the window does, for finding out why nothing shows.

use std::env;
use std::fmt::Display;

/// Set this to anything, and the app writes what it does to the terminal.
const SWITCH: &str = "KROMA_LOG";

pub(crate) struct Report {
    wanted: bool,
}

impl Report {
    pub fn new() -> Self {
        Self {
            wanted: env::var_os(SWITCH).is_some(),
        }
    }

    /// Writes what `describe` returns, and doesn't even ask for it if nobody wants to know.
    pub fn say<T: Display>(&self, describe: impl FnOnce() -> T) {
        if self.wanted {
            eprintln!("kroma: {}", describe());
        }
    }
}
