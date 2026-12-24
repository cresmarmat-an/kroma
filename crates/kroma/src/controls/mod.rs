//! The controls that come with Kroma. Each has a file of its own, and none of them can do anything
//! that an app's own control can't.

mod button;
mod container;
mod custom;
mod picture;
mod response;
mod slider;
mod text;
mod toggle;

pub use container::Container;
pub use custom::Custom;
pub use response::Response;

use std::rc::Rc;

use kroma_core::element::Element;
use kroma_core::input::Sense;
use kroma_core::layout::BoxLayout;
use kroma_core::look::panel_look;
use kroma_core::semantics::Role;
use kroma_core::style::Style;

/// An element that does nothing yet, for a control to fill in.
fn blank(name: &'static str, role: Role, label: &str) -> Element {
    Element {
        name,
        role,
        label: label.into(),
        layout: BoxLayout::default(),
        style: Style::new(),
        look: Rc::new(panel_look),
        spill: None,
        form: None,
        clips: false,
        fits_label: false,
        sense: Sense::Nothing,
        value: None,
        on: None,
        disabled: false,
    }
}
