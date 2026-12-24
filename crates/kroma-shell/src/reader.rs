//! The link to screen readers. Each system's version has the same functions.

#[cfg(not(target_os = "android"))]
mod describe;
#[cfg(not(target_os = "android"))]
mod desktop;
#[cfg(target_os = "android")]
mod none;

#[cfg(not(target_os = "android"))]
pub(crate) use desktop::{Message, ScreenReader};
#[cfg(target_os = "android")]
pub(crate) use none::{Message, ScreenReader};

use kroma_core::input::Event;

/// What a screen reader wants from the app.
#[cfg_attr(
    target_os = "android",
    expect(dead_code, reason = "nothing asks there yet")
)]
pub(crate) enum Request {
    /// It just arrived and has to hear what is in the window.
    Describe,
    /// It works an element for the user.
    Act(Event),
}
