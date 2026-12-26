//! Menus: under a button, in a row at the top of the window, inside each other, and under the
//! right mouse button.

use std::rc::Rc;

use kroma_core::builder::{Builder, ElementRef};
use kroma_core::element::Element;
use kroma_core::geometry::{Area, Insets, Point, Size};
use kroma_core::id::Id;
use kroma_core::input::{Roving, Sense};
use kroma_core::layout::{Align, BoxLayout, Direction, Length};
use kroma_core::look::{State, label_look};
use kroma_core::paint::{Painter, TextPlace};
use kroma_core::path::{Path, Stroke};
use kroma_core::popup::{Anchor, Popup, PopupKind};
use kroma_core::scroll::{Axis, Scrolling};
use kroma_core::semantics::Role;
use kroma_core::style::Style;
use kroma_core::theme::Theme;

use super::button::DISABLED_OPACITY;
use super::{Container, Response};
use crate::Ui;

/// Room for a tick before the words, and for an arrow after them.
const TICK: f32 = 22.0;
const ARROW: f32 = 20.0;
/// Space between the words of an item and the keys that do the same.
const KEYS_GAP: f32 = 28.0;
const NARROWEST: f32 = 150.0;
/// A menu keeps this far away from the top and bottom of the window together.
const WINDOW_MARGIN: f32 = 12.0;

impl<'b> Ui<'_, 'b> {
    /// Puts [`menu`](Ui::menu)s side by side. While one is open, the mouse opens the others.
    pub fn menu_bar(&mut self, content: impl FnOnce(&mut Ui)) -> Container<'_, 'b> {
        let layout = BoxLayout {
            direction: Direction::Row,
            align: Align::Center,
            ..BoxLayout::default()
        };
        let element = Element {
            layout,
            roves: Some(Roving {
                across: true,
                picks: false,
            }),
            ..Element::new("menu_bar", Role::MenuBar, "")
        };
        let element = self
            .builder
            .nest(element, |builder| content(&mut Ui { builder }));
        Container {
            builder: self.builder,
            element,
        }
    }

    /**
        Adds a button that opens a menu. Fill it with [`Ui::item`]s, or with anything else:

        ```no_run
        # kroma::run("Menu", |ui| {
        ui.menu("File", |ui| {
            if ui.item("Open").keys("Ctrl+O").clicked() {
                // ...
            }
            ui.separator();
            ui.submenu("Export", |ui| {
                ui.item("As a picture");
            });
        });
        # });
        ```
    */
    pub fn menu(
        &mut self,
        label: impl AsRef<str>,
        content: impl FnOnce(&mut Ui),
    ) -> Response<'_, 'b> {
        let bar = self.builder.around("menu_bar");
        let style = match bar {
            Some(_) => bar_style(self.theme()),
            None => super::button::plain_style(self.theme()),
        };
        let element = self.builder.add(Element {
            style,
            look: Rc::new(label_look),
            fits_label: true,
            sense: Sense::Click,
            ..Element::new("menu", Role::Button, label.as_ref())
        });
        let owner = self.builder.id(element);
        if self.builder.interaction(element).clicks > 0 {
            if self.builder.is_open(owner) {
                self.builder.close(owner);
            } else {
                self.builder.open(owner, None);
            }
        }
        let is_open = self.builder.is_open(owner);
        if is_open && bar.is_some() {
            let lit = self.theme().text.alpha(0.1);
            self.builder.restyle(element, Style::new().fill(lit));
        }
        self.builder.set_expanded(element, is_open);
        if is_open {
            let popup = Popup {
                owner,
                kind: PopupKind::Menu,
                anchor: Anchor::Below(owner),
                bar,
            };
            self.open_menu(label.as_ref(), popup, NARROWEST, content);
        }
        Response {
            builder: self.builder,
            element,
        }
    }

    /// Adds something to do to a menu. Picking it closes the menu.
    pub fn item(&mut self, label: impl AsRef<str>) -> Response<'_, 'b> {
        let element = self.menu_item("item", Role::MenuItem, label.as_ref(), None);
        if self.builder.interaction(element).clicks > 0 {
            self.builder.close_menus();
        }
        Response {
            builder: self.builder,
            element,
        }
    }

    /// Adds something to a menu that is on or off, with a tick while it is on.
    pub fn check_item(&mut self, label: impl AsRef<str>, on: &mut bool) -> Response<'_, 'b> {
        let element = self.menu_item("item", Role::MenuItem, label.as_ref(), Some(*on));
        if self.builder.interaction(element).clicks > 0 {
            *on = !*on;
            self.builder.set_changed(element, true);
            self.builder.close_menus();
        }
        Response {
            builder: self.builder,
            element,
        }
    }

    /// Adds a menu inside a menu. It opens beside this item.
    pub fn submenu(
        &mut self,
        label: impl AsRef<str>,
        content: impl FnOnce(&mut Ui),
    ) -> Response<'_, 'b> {
        let element = self.menu_item("submenu", Role::MenuItem, label.as_ref(), None);
        self.builder.redraw_with(element, Rc::new(submenu_look));
        self.builder
            .relayout(element, |layout| layout.padding.right += ARROW);
        let owner = self.builder.id(element);
        // The engine opens it by itself when the mouse gets there.
        if self.builder.interaction(element).clicks > 0 && !self.builder.is_open(owner) {
            self.builder.open(owner, None);
        }
        let is_open = self.builder.is_open(owner);
        self.builder.set_expanded(element, is_open);
        if is_open {
            let popup = Popup {
                owner,
                kind: PopupKind::Menu,
                anchor: Anchor::Beside(owner),
                bar: None,
            };
            self.open_menu(label.as_ref(), popup, NARROWEST, content);
        }
        Response {
            builder: self.builder,
            element,
        }
    }

    /// Adds a thin line between things.
    pub fn separator(&mut self) -> Response<'_, 'b> {
        let theme = self.theme();
        let layout = BoxLayout {
            width: Length::Fill(1.0),
            height: (theme.spacing + 1.0).into(),
            ..BoxLayout::default()
        };
        let style = Style::new().fill(theme.outline);
        let element = self.builder.add(Element {
            layout,
            style,
            look: Rc::new(line_look),
            ..Element::new("separator", Role::Separator, "")
        });
        Response {
            builder: self.builder,
            element,
        }
    }

    pub(super) fn menu_item(
        &mut self,
        name: &'static str,
        role: Role,
        label: &str,
        on: Option<bool>,
    ) -> ElementRef {
        let theme = self.theme();
        let style = Style::new()
            .text(theme.text)
            .radius(theme.radius * 0.7)
            .hovered(|style| style.fill(theme.accent.alpha(0.16)))
            .pressed(|style| style.fill(theme.accent.alpha(0.28)))
            .disabled(|style| style.opacity(DISABLED_OPACITY));
        let layout = BoxLayout {
            width: Length::Fill(1.0),
            padding: Insets {
                left: TICK + 4.0,
                right: theme.spacing * 2.0,
                top: theme.spacing * 0.7,
                bottom: theme.spacing * 0.7,
            },
            ..BoxLayout::default()
        };
        self.builder.add(Element {
            layout,
            style,
            look: Rc::new(item_look),
            fits_label: true,
            sense: Sense::Click,
            on,
            ..Element::new(name, role, label)
        })
    }

    /// Opens a surface with things below each other, which scrolls if the window is too small.
    pub(super) fn open_menu(
        &mut self,
        label: &str,
        popup: Popup,
        narrowest: f32,
        content: impl FnOnce(&mut Ui),
    ) -> ElementRef {
        let window = self.window_size();
        let theme = self.theme();
        let edge = theme.spacing / 2.0;
        let layout = BoxLayout {
            padding: Insets::all(edge),
            keeps_sizes: true,
            align: Align::Stretch,
            min: Size::new(narrowest, 0.0),
            max: Size::new(
                (window.width - WINDOW_MARGIN).max(0.0),
                (window.height - WINDOW_MARGIN).max(0.0),
            ),
            place: Some(Point::default()),
            ..BoxLayout::default()
        };
        let element = Element {
            layout,
            style: menu_style(theme),
            popup: Some(popup),
            scrolling: Some(Scrolling::new(Axis::Down)),
            ..Element::new("popup", Role::Menu, label)
        };
        self.builder.key(("popup", popup.owner));
        self.builder
            .nest(element, |builder| content(&mut Ui { builder }))
    }
}

impl Response<'_, '_> {
    /**
        Shows the keys that do the same as a menu item, such as `"Ctrl+S"`. It only shows them:
        [`Ui::shortcut`] makes them work.
    */
    pub fn keys(self, keys: impl AsRef<str>) -> Self {
        let keys: Rc<str> = keys.as_ref().into();
        let width = self.builder.measure(self.element, &keys).width;
        self.builder.relayout(self.element, |layout| {
            layout.padding.right += width + KEYS_GAP
        });
        self.look(move |paint: &mut Painter, state: &State| {
            item_look(paint, state);
            let left = state.area.right() - state.theme.spacing * 2.0 - width;
            let place = Area::new(left, state.content().y, width + 1.0, state.content().height);
            let color = state.theme.text_quiet;
            paint.text_at(place, &keys, color, TextPlace::Start);
        })
    }

    /// Adds a menu that the right mouse button opens, and the menu key of the keyboard.
    pub fn context_menu(self, content: impl FnOnce(&mut Ui)) -> Self {
        add_context_menu(self.builder, self.element, content);
        self
    }
}

impl Container<'_, '_> {
    /// Adds a menu that the right mouse button opens anywhere in it.
    pub fn context_menu(self, content: impl FnOnce(&mut Ui)) -> Self {
        add_context_menu(self.builder, self.element, content);
        self
    }
}

fn add_context_menu(builder: &mut Builder, element: ElementRef, content: impl FnOnce(&mut Ui)) {
    builder.set_has_menu(element);
    let owner: Id = builder.id(element);
    if let Some(at) = builder.interaction(element).menu {
        builder.open(owner, Some(at));
    }
    if let Some(at) = builder.asked_at(owner) {
        let popup = Popup {
            owner,
            kind: PopupKind::Menu,
            anchor: Anchor::At(at),
            bar: None,
        };
        Ui { builder }.open_menu("Menu", popup, NARROWEST, content);
    }
}

fn bar_style(theme: &Theme) -> Style {
    Style::new()
        .text(theme.text)
        .radius(theme.radius * 0.7)
        .padding(theme.spacing * 1.25, theme.spacing * 0.6)
        .hovered(|style| style.fill(theme.text.alpha(0.1)))
        .pressed(|style| style.fill(theme.text.alpha(0.14)))
        .disabled(|style| style.opacity(DISABLED_OPACITY))
}

/// The surface of everything that opens over the window.
pub(super) fn menu_style(theme: &Theme) -> Style {
    Style::new()
        .fill(theme.surface)
        .border(1.0, theme.outline)
        .radius(theme.radius)
        .shadow(theme.shadow(), theme.spacing / 2.0, theme.spacing * 2.5)
}

/// The words of an item, with a tick before them if it is on.
fn item_look(paint: &mut Painter, state: &State) {
    paint.panel(state.area, state.style);
    let color = state.style.text;
    if state.on_amount > 0.0 {
        let middle = Point::new(state.area.x + TICK / 2.0 + 3.0, state.area.center().y);
        tick(
            paint,
            middle,
            12.0,
            color.alpha(color.opacity * state.on_amount),
        );
    }
    paint.text_at(state.content(), state.label, color, TextPlace::Start);
}

fn submenu_look(paint: &mut Painter, state: &State) {
    item_look(paint, state);
    let middle = Point::new(
        state.area.right() - ARROW / 2.0 - 2.0,
        state.area.center().y,
    );
    arrow(paint, middle, -90.0, state.theme.text_quiet);
}

fn line_look(paint: &mut Painter, state: &State) {
    let middle = Area {
        y: state.area.center().y - 0.5,
        height: 1.0,
        ..state.area
    };
    paint.rounded(middle, 0.0, state.style.fill.clone());
}

/// A small tick, as tall as `size`.
pub(super) fn tick(paint: &mut Painter, middle: Point, size: f32, color: kroma_core::color::Color) {
    let at = |x: f32, y: f32| Point::new(middle.x + x * size, middle.y + y * size);
    let sign = Path::new()
        .move_to(at(-0.4, 0.02))
        .line_to(at(-0.12, 0.3))
        .line_to(at(0.42, -0.3));
    paint.stroke(&sign, Stroke::new(size * 0.16), color);
}

/// A small arrowhead that points down, turned by some degrees.
pub(super) fn arrow(
    paint: &mut Painter,
    middle: Point,
    degrees: f32,
    color: kroma_core::color::Color,
) {
    let sign = Path::new()
        .move_to((middle.x - 3.5, middle.y - 1.75))
        .line_to((middle.x, middle.y + 1.75))
        .line_to((middle.x + 3.5, middle.y - 1.75))
        .turned(degrees, middle);
    paint.stroke(&sign, Stroke::new(1.6), color);
}
