//! Picks one of several things from a list that opens.

use std::rc::Rc;

use kroma_core::element::Element;
use kroma_core::geometry::Point;
use kroma_core::input::Sense;
use kroma_core::layout::BoxLayout;
use kroma_core::look::{State, label_look};
use kroma_core::paint::{Painter, TextPlace};
use kroma_core::popup::{Anchor, Popup, PopupKind};
use kroma_core::semantics::Role;

use super::Response;
use super::button::plain_style;
use super::menu::arrow;
use crate::Ui;

/// Room for the arrow after the words.
const ARROW: f32 = 22.0;

impl<'b> Ui<'_, 'b> {
    /**
        Lets the user pick one of several things from a list that opens. `chosen` is its place in
        the list. The label is what a screen reader says, so show it beside the list too.
    */
    pub fn select(
        &mut self,
        label: impl AsRef<str>,
        chosen: &mut usize,
        options: &[impl AsRef<str>],
    ) -> Response<'_, 'b> {
        let theme = self.theme();
        let style = plain_style(theme);
        let shown: Rc<str> = options.get(*chosen).map_or("", AsRef::as_ref).into();
        let mut element = Element {
            layout: BoxLayout::default(),
            style,
            look: Rc::new(label_look),
            sense: Sense::Click,
            ..Element::new("select", Role::ComboBox, label.as_ref())
        };
        element.text = Some(shown.clone());
        let element = self.builder.add(element);
        // The longest option decides the width, so picking another one moves nothing.
        let mut widest = self.builder.measure(element, "X");
        for option in options {
            let size = self.builder.measure(element, option.as_ref());
            widest.width = widest.width.max(size.width);
            widest.height = widest.height.max(size.height);
        }
        let down = self.theme().spacing;
        let across = down * 2.0;
        self.builder.relayout(element, |layout| {
            layout.width = (widest.width.ceil() + across * 2.0 + ARROW).into();
            layout.height = (widest.height + down * 2.0).into();
        });
        let words = shown.clone();
        self.builder.redraw_with(
            element,
            Rc::new(move |paint: &mut Painter, state: &State| select_look(paint, state, &words)),
        );

        let owner = self.builder.id(element);
        if self.builder.interaction(element).clicks > 0 && !options.is_empty() {
            self.builder.open(owner, None);
        }
        let is_open = self.builder.is_open(owner);
        self.builder.set_expanded(element, is_open);
        if is_open {
            let popup = Popup {
                owner,
                kind: PopupKind::Menu,
                anchor: Anchor::Below(owner),
                bar: None,
            };
            let width = self
                .builder
                .last_area(element)
                .map_or(0.0, |area| area.width);
            let mut picked = None;
            self.open_menu(label.as_ref(), popup, width, |ui| {
                for (index, option) in options.iter().enumerate() {
                    let is_on = index == *chosen;
                    let item = ui.menu_item("option", Role::Option, option.as_ref(), Some(is_on));
                    if ui.builder.interaction(item).clicks > 0 {
                        picked = Some(index);
                    }
                }
            });
            if let Some(picked) = picked {
                self.builder.set_changed(element, picked != *chosen);
                *chosen = picked;
                self.builder.close(owner);
            }
        }
        Response {
            builder: self.builder,
            element,
        }
    }
}

fn select_look(paint: &mut Painter, state: &State, words: &str) {
    paint.panel(state.area, state.style);
    paint.text_at(state.content(), words, state.style.text, TextPlace::Start);
    let middle = Point::new(
        state.area.right() - ARROW / 2.0 - 5.0,
        state.area.center().y,
    );
    arrow(paint, middle, 0.0, state.theme.text_quiet);
}
