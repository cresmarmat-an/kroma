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
use kroma_core::style::Style;

use super::menu::menu_style;
use crate::Ui;

/// How wide a dialog gets if the app says nothing else.
const WIDEST: f32 = 440.0;
const WINDOW_MARGIN: f32 = 24.0;
/// How dark the window behind it gets.
const SHADE: f32 = 0.4;

/**
    What a dialog is like, for more than a title in the middle of the window:

    ```no_run
    use kroma::{Dialog, Style};

    # let (mut is_open, mut words) = (true, String::new());
    # kroma::run("Commands", move |ui| {
    let commands = Dialog::new("Commands")
        .heading(false)
        .top(48.0)
        .widest(600.0)
        .style(Style::new().padding(8.0, 8.0));
    ui.dialog_with(commands, &mut is_open, |ui| {
        ui.text_field("Search", &mut words);
    });
    # });
    ```
*/
#[derive(Clone, Debug)]
pub struct Dialog {
    title: String,
    heading: bool,
    widest: f32,
    top: Option<f32>,
    shade: f32,
    style: Style,
}

impl Dialog {
    /// A dialog with a title, which tells it from others and is what a screen reader says.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            heading: true,
            widest: WIDEST,
            top: None,
            shade: SHADE,
            style: Style::new(),
        }
    }

    /// Shows the title as a heading, or leaves that to you. Usually it shows.
    pub fn heading(mut self, shows: bool) -> Self {
        self.heading = shows;
        self
    }

    /// Lets it be this wide. It is only as wide as what is in it needs, and never wider than the
    /// window.
    pub fn widest(mut self, width: f32) -> Self {
        self.widest = width;
        self
    }

    /// Puts it this far below the top of the window, and not in the middle.
    pub fn top(mut self, distance: f32) -> Self {
        self.top = Some(distance);
        self
    }

    /// Sets how dark the window behind it gets. 0 leaves it as it is, and 1 is black.
    pub fn shade(mut self, shade: f32) -> Self {
        self.shade = shade;
        self
    }

    /// Changes its look, such as its background, its corners and the space at its edges.
    pub fn style(mut self, style: Style) -> Self {
        self.style = style;
        self
    }
}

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
        self.dialog_with(Dialog::new(title.as_ref()).widest(widest), open, content);
    }

    /// Does the same as [`Ui::dialog`], with more to say about how: see [`Dialog`].
    pub fn dialog_with(&mut self, dialog: Dialog, open: &mut bool, content: impl FnOnce(&mut Ui)) {
        if !*open {
            return;
        }
        let window = self.window_size();
        let owner = self.builder.open_id().child(("dialog", &*dialog.title));
        if self.builder.was_dismissed(owner) {
            *open = false;
            return;
        }
        let layout = BoxLayout {
            width: window.width.into(),
            height: window.height.into(),
            align: Align::Center,
            justify: if dialog.top.is_some() {
                Justify::Start
            } else {
                Justify::Center
            },
            padding: Insets {
                top: dialog.top.unwrap_or_default().max(0.0),
                ..Insets::default()
            },
            place: Some(Point::default()),
            ..BoxLayout::default()
        };
        let color = BLACK.alpha(dialog.shade.clamp(0.0, 1.0));
        let shade = move |paint: &mut Painter, state: &State| paint.rect(state.area, color);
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
            ui.dialog_card(dialog, window, content);
        });
    }

    fn dialog_card(
        &mut self,
        dialog: Dialog,
        window: Size,
        content: impl FnOnce(&mut Ui),
    ) -> ElementRef {
        let theme = self.theme();
        let above = dialog.top.map_or(WINDOW_MARGIN / 2.0, |top| top.max(0.0));
        let layout = BoxLayout {
            gap: theme.spacing * 1.5,
            padding: Insets::all(theme.spacing * 2.5),
            keeps_sizes: true,
            width: Length::Auto,
            max: Size::new(
                dialog.widest.min(window.width - WINDOW_MARGIN).max(0.0),
                (window.height - above - WINDOW_MARGIN / 2.0).max(0.0),
            ),
            ..BoxLayout::default()
        };
        let element = Element {
            layout,
            style: dialog
                .style
                .over(menu_style(theme).radius(theme.radius * 1.5)),
            scrolling: Some(Scrolling::new(Axis::Down)),
            ..Element::new("dialog", Role::Dialog, &dialog.title)
        };
        self.builder.nest(element, |builder| {
            let ui = &mut Ui { builder };
            if dialog.heading {
                ui.heading(&dialog.title);
            }
            content(ui);
        })
    }
}
