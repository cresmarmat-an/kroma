//! A small panel beside what it belongs to.

use kroma_core::builder::{Builder, ElementRef};
use kroma_core::element::Element;
use kroma_core::geometry::{Insets, Point, Size};
use kroma_core::layout::BoxLayout;
use kroma_core::popup::{Anchor, Popup, PopupKind};
use kroma_core::scroll::{Axis, Scrolling};
use kroma_core::semantics::Role;

use super::menu::menu_style;
use super::{Container, Response};
use crate::Ui;

/// It keeps this far away from the edges of the window together.
const WINDOW_MARGIN: f32 = 12.0;

impl Response<'_, '_> {
    /**
        Shows a small panel below the control for as long as `open` is true, with anything in it. A
        press outside and Escape close it, and so does your code by setting `open` to false:

        ```no_run
        # let (mut filters, mut words) = (false, String::new());
        # kroma::run("Filter", move |ui| {
        let button = ui.button("Filter");
        filters |= button.clicked();
        button.popover(&mut filters, |ui| {
            ui.text_field("Contains", &mut words);
        });
        # });
        ```
    */
    pub fn popover(self, open: &mut bool, content: impl FnOnce(&mut Ui)) -> Self {
        add_popover(self.builder, self.element, open, content);
        self
    }

    /**
        Where in the window it is, in logical pixels, or nothing before it was drawn once. While you
        ask, your code runs again whenever that changes.
    */
    pub fn area(&mut self) -> Option<kroma_core::geometry::Area> {
        self.builder.place(self.element)
    }
}

impl Container<'_, '_> {
    /// Shows a small panel below the container. It works like [`Response::popover`].
    pub fn popover(self, open: &mut bool, content: impl FnOnce(&mut Ui)) -> Self {
        add_popover(self.builder, self.element, open, content);
        self
    }

    /// Where in the window it is. It works like [`Response::area`].
    pub fn area(&mut self) -> Option<kroma_core::geometry::Area> {
        self.builder.place(self.element)
    }
}

fn add_popover(
    builder: &mut Builder,
    element: ElementRef,
    open: &mut bool,
    content: impl FnOnce(&mut Ui),
) {
    let anchor = builder.id(element);
    let owner = anchor.child("popover");
    if builder.was_dismissed(owner) {
        *open = false;
    }
    builder.set_expanded(element, *open);
    if !*open {
        return;
    }
    let label = builder.label(element);
    let window = builder.window();
    let theme = builder.theme();
    let most = |length: f32| (length - WINDOW_MARGIN).max(0.0);
    let layout = BoxLayout {
        gap: theme.spacing,
        padding: Insets::all(theme.spacing * 1.5),
        keeps_sizes: true,
        max: Size::new(most(window.width), most(window.height)),
        place: Some(Point::default()),
        ..BoxLayout::default()
    };
    let panel = Element {
        layout,
        style: menu_style(theme),
        popup: Some(Popup {
            owner,
            kind: PopupKind::Panel,
            anchor: Anchor::Below(anchor),
            bar: None,
        }),
        scrolling: Some(Scrolling::new(Axis::Down)),
        ..Element::new("popover", Role::Dialog, &label)
    };
    builder.key(owner);
    builder.nest(panel, |builder| content(&mut Ui { builder }));
}
