//! A question that has to be answered first.

use std::rc::Rc;

use kroma_core::builder::ElementRef;
use kroma_core::color::BLACK;
use kroma_core::element::Element;
use kroma_core::geometry::{Insets, Point, Size};
use kroma_core::layout::{Align, BoxLayout, Justify, Length};
use kroma_core::look::State;
use kroma_core::paint::Painter;
use kroma_core::popup::{Anchor, Popup, PopupKind};
use kroma_core::scroll::{Axis, Scrolling};
use kroma_core::semantics::Role;

use super::menu::menu_style;
use crate::Ui;

/// How wide a dialog gets if the app says nothing else.
const WIDEST: f32 = 440.0;
const WINDOW_MARGIN: f32 = 24.0;
/// How dark the window behind it gets.
const SHADE: f32 = 0.4;

impl Ui<'_, '_> {
    /**
        Shows a dialog over the window for as long as `open` is true. Nothing behind it works
        until then. Escape closes it, and so does your code by setting `open` to false:

        ```no_run
        # let mut asking = true;
        # kroma::run("Dialog", move |ui| {
        let mut answered = false;
        ui.dialog("Delete the map?", &mut asking, |ui| {
            ui.text("You can't get it back.");
            ui.row(|ui| {
                answered |= ui.button("Keep it").clicked();
                if ui.main_button("Delete").clicked() {
                    // ...
                    answered = true;
                }
            });
        });
        asking &= !answered;
        # });
        ```
    */
    pub fn dialog(
        &mut self,
        title: impl AsRef<str>,
        open: &mut bool,
        content: impl FnOnce(&mut Ui),
    ) {
        self.dialog_sized(title, open, WIDEST, content);
    }

    /**
        Shows a dialog that may be this wide, in logical pixels, as for settings or two columns.
        It is only as wide as what is in it needs, and never wider than the window. Something with
        `Length::Fill(1.0)` as its width uses all of it.
    */
    pub fn dialog_sized(
        &mut self,
        title: impl AsRef<str>,
        open: &mut bool,
        widest: f32,
        content: impl FnOnce(&mut Ui),
    ) {
        if !*open {
            return;
        }
        let window = self.window_size();
        let owner = self.builder.open_id().child(("dialog", title.as_ref()));
        if self.builder.was_dismissed(owner) {
            *open = false;
            return;
        }
        let layout = BoxLayout {
            width: window.width.into(),
            height: window.height.into(),
            align: Align::Center,
            justify: Justify::Center,
            place: Some(Point::default()),
            ..BoxLayout::default()
        };
        let shade = |paint: &mut Painter, state: &State| {
            paint.rect(state.area, BLACK.alpha(SHADE));
        };
        let behind = Element {
            layout,
            look: Rc::new(shade),
            popup: Some(Popup {
                owner,
                kind: PopupKind::Dialog,
                anchor: Anchor::Window,
                bar: None,
            }),
            ..Element::new("dialog_shade", Role::Group, "")
        };
        self.builder.key(("dialog", owner));
        self.builder.nest(behind, |builder| {
            let ui = &mut Ui { builder };
            ui.dialog_card(title.as_ref(), window, widest, content);
        });
    }

    fn dialog_card(
        &mut self,
        title: &str,
        window: Size,
        widest: f32,
        content: impl FnOnce(&mut Ui),
    ) -> ElementRef {
        let theme = self.theme();
        let layout = BoxLayout {
            gap: theme.spacing * 1.5,
            padding: Insets::all(theme.spacing * 2.5),
            keeps_sizes: true,
            width: Length::Auto,
            max: Size::new(
                widest.min(window.width - WINDOW_MARGIN).max(0.0),
                (window.height - WINDOW_MARGIN).max(0.0),
            ),
            ..BoxLayout::default()
        };
        let element = Element {
            layout,
            style: menu_style(theme).radius(theme.radius * 1.5),
            scrolling: Some(Scrolling::new(Axis::Down)),
            ..Element::new("dialog", Role::Dialog, title)
        };
        self.builder.nest(element, |builder| {
            let ui = &mut Ui { builder };
            ui.heading(title);
            content(ui);
        })
    }
}
