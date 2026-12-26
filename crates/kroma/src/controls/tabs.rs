//! A row of tabs over several pages.

use std::rc::Rc;

use kroma_core::element::Element;
use kroma_core::geometry::Area;
use kroma_core::input::{Roving, Sense};
use kroma_core::layout::{Align, BoxLayout, Direction, Length};
use kroma_core::look::State;
use kroma_core::paint::{Painter, TextPlace};
use kroma_core::semantics::Role;
use kroma_core::style::Style;

use super::Response;
use super::button::DISABLED_OPACITY;
use crate::Ui;

const LINE: f32 = 2.0;

impl<'b> Ui<'_, 'b> {
    /**
        Adds a row of tabs. `chosen` is the place of the one that is on. Show its page below:

        ```no_run
        # let mut page = 0;
        # kroma::run("Tabs", move |ui| {
        ui.tabs(&mut page, &["General", "Sound"]);
        match page {
            0 => ui.text("Everything else"),
            _ => ui.text("How loud it is"),
        };
        # });
        ```
    */
    pub fn tabs(&mut self, chosen: &mut usize, names: &[impl AsRef<str>]) -> Response<'_, 'b> {
        let theme = self.theme();
        let outline = theme.outline;
        let layout = BoxLayout {
            direction: Direction::Row,
            align: Align::End,
            width: Length::Fill(1.0),
            ..BoxLayout::default()
        };
        let line = move |paint: &mut Painter, state: &State| {
            let area = Area {
                y: state.area.bottom() - 1.0,
                height: 1.0,
                ..state.area
            };
            paint.rect(area, outline);
        };
        let row = Element {
            layout,
            look: Rc::new(line),
            roves: Some(Roving {
                across: true,
                picks: true,
            }),
            ..Element::new("tabs", Role::TabList, "")
        };
        let before = *chosen;
        let element = self.builder.nest(row, |builder| {
            let mut ui = Ui { builder };
            for (index, name) in names.iter().enumerate() {
                if ui.tab(name.as_ref(), index == before) {
                    *chosen = index;
                }
            }
        });
        self.builder.set_changed(element, *chosen != before);
        Response {
            builder: self.builder,
            element,
        }
    }

    fn tab(&mut self, name: &str, is_on: bool) -> bool {
        let theme = self.theme();
        let style = Style::new()
            .text(theme.text)
            .radius(theme.radius * 0.7)
            .padding(theme.spacing * 1.5, theme.spacing)
            .font_weight(550.0)
            .disabled(|style| style.opacity(DISABLED_OPACITY));
        let element = self.builder.add(Element {
            style,
            look: Rc::new(tab_look),
            fits_label: true,
            sense: Sense::Click,
            on: Some(is_on),
            ..Element::new("tab", Role::Tab, name)
        });
        self.builder.interaction(element).clicks > 0
    }
}

fn tab_look(paint: &mut Painter, state: &State) {
    let theme = state.theme;
    let lit = state.hover_amount * (1.0 - state.on_amount);
    let inside = Area {
        height: state.area.height - LINE * 2.0,
        ..state.area
    };
    paint.rounded(inside, state.style.radius, theme.text.alpha(0.07 * lit));
    let color = theme
        .text_quiet
        .mix(state.style.text, state.on_amount.max(lit));
    paint.text_at(state.content(), state.label, color, TextPlace::Start);
    if state.on_amount > 0.0 {
        let shrunk = state.area.width * (1.0 - state.on_amount) / 2.0;
        let line = Area::new(
            state.area.x + shrunk,
            state.area.bottom() - LINE,
            state.area.width - shrunk * 2.0,
            LINE,
        );
        paint.rounded(line, LINE / 2.0, theme.accent);
    }
}
