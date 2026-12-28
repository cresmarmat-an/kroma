//! Things that hold other things, which can be folded away.

use std::rc::Rc;

use kroma_core::builder::ElementRef;
use kroma_core::element::Element;
use kroma_core::geometry::{Insets, Point};
use kroma_core::input::{Roving, Sense};
use kroma_core::layout::{BoxLayout, Length};
use kroma_core::look::State;
use kroma_core::paint::{Painter, TextPlace};
use kroma_core::semantics::Role;
use kroma_core::style::Style;

use super::button::DISABLED_OPACITY;
use super::menu::arrow;
use super::{Container, Response};
use crate::Ui;

/// How much further right each level starts, and the room for the arrow.
const LEVEL: f32 = 16.0;
const ARROW: f32 = 20.0;

/// What is remembered about a branch.
const FOLDED: f32 = 0.0;
const UNFOLDED: f32 = 1.0;

impl<'b> Ui<'_, 'b> {
    /**
        Holds [`Ui::branch`]es and [`Ui::leaf`]s. Up and down go through them, and left and right
        fold a branch:

        ```no_run
        # kroma::run("Tree", |ui| {
        ui.tree(|ui| {
            ui.branch("Level", |ui| {
                ui.leaf("Camera").selected(true);
                ui.leaf("Sun");
            });
        });
        # });
        ```
    */
    pub fn tree(&mut self, content: impl FnOnce(&mut Ui)) -> Container<'_, 'b> {
        let element = Element {
            layout: BoxLayout {
                width: Length::Fill(1.0),
                ..BoxLayout::default()
            },
            roves: Some(Roving {
                across: false,
                picks: false,
            }),
            ..Element::new("tree", Role::Tree, "")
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
        Adds something to a tree that holds other things. It starts open, and Kroma remembers what
        the user folds. To decide that yourself, use [`Ui::branch_open`].
    */
    pub fn branch(
        &mut self,
        label: impl AsRef<str>,
        content: impl FnOnce(&mut Ui),
    ) -> Response<'_, 'b> {
        let depth = self.builder.depth("branch_content");
        let element = self.tree_item(label.as_ref(), depth);
        let id = self.builder.id(element);
        let mut is_open = self.builder.recall(id) != Some(FOLDED);
        self.fold(element, depth, &mut is_open, content);
        self.builder
            .remember(id, if is_open { UNFOLDED } else { FOLDED });
        Response {
            builder: self.builder,
            element,
        }
    }

    /**
        Adds something to a tree that shows what it holds while `open` is true. The user changes
        that, and so can your code. What is folded isn't even asked for, so a tree may stand for
        very many things:

        ```no_run
        # let mut open = std::collections::HashMap::new();
        # kroma::run("Files", move |ui| {
        ui.tree(|ui| {
            for folder in ["Pictures", "Music"] {
                let is_open = open.entry(folder).or_insert(false);
                ui.branch_open(folder, is_open, |ui| {
                    ui.leaf("One file");
                });
            }
        });
        # });
        ```
    */
    pub fn branch_open(
        &mut self,
        label: impl AsRef<str>,
        open: &mut bool,
        content: impl FnOnce(&mut Ui),
    ) -> Response<'_, 'b> {
        let depth = self.builder.depth("branch_content");
        let element = self.tree_item(label.as_ref(), depth);
        let before = *open;
        self.fold(element, depth, open, content);
        self.builder.set_changed(element, *open != before);
        Response {
            builder: self.builder,
            element,
        }
    }

    /// Lets the user fold a branch, and adds what is in it while it is open.
    fn fold(
        &mut self,
        element: ElementRef,
        depth: usize,
        open: &mut bool,
        content: impl FnOnce(&mut Ui),
    ) {
        let id = self.builder.id(element);
        let interaction = self.builder.interaction(element);
        let on_arrow = interaction
            .at
            .is_some_and(|at| at.x < arrow_middle(depth) + ARROW / 2.0);
        if on_arrow || interaction.double {
            *open = !*open;
        } else if interaction.steps != 0.0 {
            *open = interaction.steps > 0.0;
        }
        let is_open = *open;
        self.builder.set_expanded(element, is_open);
        let look = move |paint: &mut Painter, state: &State| {
            item_look(paint, state);
            let middle = Point::new(state.area.x + arrow_middle(depth), state.area.center().y);
            let turned = if is_open { 0.0 } else { -90.0 };
            arrow(paint, middle, turned, state.theme.text_quiet);
        };
        self.builder.redraw_with(element, Rc::new(look));
        if is_open {
            let layout = BoxLayout {
                width: Length::Fill(1.0),
                ..BoxLayout::default()
            };
            self.builder.key(("content", id));
            self.container("branch_content", layout, Style::new(), content);
        }
    }

    /// Adds something to a tree that holds nothing.
    pub fn leaf(&mut self, label: impl AsRef<str>) -> Response<'_, 'b> {
        let depth = self.builder.depth("branch_content");
        let element = self.tree_item(label.as_ref(), depth);
        Response {
            builder: self.builder,
            element,
        }
    }

    fn tree_item(&mut self, label: &str, depth: usize) -> ElementRef {
        let theme = self.theme();
        let style = Style::new()
            .text(theme.text)
            .radius(theme.radius * 0.6)
            .hovered(|style| style.fill(theme.text.alpha(0.07)))
            .disabled(|style| style.opacity(DISABLED_OPACITY));
        let layout = BoxLayout {
            width: Length::Fill(1.0),
            padding: Insets {
                left: arrow_middle(depth) + ARROW / 2.0 + 2.0,
                right: theme.spacing,
                top: theme.spacing * 0.5,
                bottom: theme.spacing * 0.5,
            },
            ..BoxLayout::default()
        };
        self.builder.add(Element {
            layout,
            style,
            look: Rc::new(item_look),
            fits_label: true,
            one_line: true,
            sense: Sense::Click,
            ..Element::new("tree_item", Role::TreeItem, label)
        })
    }
}

impl Response<'_, '_> {
    /// Marks it as the one that was picked, as in a tree or a list.
    pub fn selected(self, selected: bool) -> Self {
        self.builder.set_on(self.element, selected);
        self
    }
}

fn arrow_middle(depth: usize) -> f32 {
    depth as f32 * LEVEL + ARROW / 2.0 + 2.0
}

fn item_look(paint: &mut Painter, state: &State) {
    paint.panel(state.area, state.style);
    if state.on_amount > 0.0 {
        let color = state.theme.accent.alpha(0.24 * state.on_amount);
        paint.rounded(state.area, state.style.radius, color);
    }
    let color = state.style.text;
    paint.text_at(state.content(), state.label, color, TextPlace::Line);
}
