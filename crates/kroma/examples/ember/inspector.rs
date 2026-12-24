//! The settings of the effect on the right: its name, its colors and how it moves.

mod wheel;

use kroma::{Align, Area, Color, Length, Painter, Role, State, Style, Ui};

use crate::app::Ember;
use crate::colors::{CURVES, FORCES, NUMBERS, PANEL, TEXT};
use crate::parts::{number, title};

const INSIDE: f32 = 240.0;
const SWATCH: f32 = 30.0;
const AGES: [&str; 4] = ["Core", "Flame", "Edge", "Smoke"];

pub fn inspector(ui: &mut Ui, ember: &mut Ember) {
    ui.scroll(|ui| {
        title(ui, "Effect");
        ui.text_field("Name", &mut ember.name)
            .hint("Name")
            .width(Length::Fill(1.0));
        gap(ui);
        title(ui, "Color over life");
        ages(ui, ember);
        wheel::wheel(ui, &mut ember.effect.colors[ember.age], INSIDE);
        gap(ui);
        title(ui, "Motion");
        let effect = &mut ember.effect;
        number(ui, "Rate", &mut effect.rate, NUMBERS, INSIDE);
        number(ui, "Size", &mut effect.size, CURVES, INSIDE);
        number(ui, "Rise", &mut effect.rise, FORCES, INSIDE);
        number(ui, "Sway", &mut effect.sway, FORCES, INSIDE);
        gap(ui);
        ui.toggle("Sparks", &mut effect.parts.sparks);
        ui.toggle("Smoke", &mut effect.parts.smoke);
    })
    .gap(8.0)
    .padding(14.0)
    .align(Align::Stretch)
    .style(Style::new().fill(PANEL));
}

fn gap(ui: &mut Ui) {
    ui.column(|_| ()).height(4.0);
}

/// One swatch for each age of a circle. The wheel changes the chosen one.
fn ages(ui: &mut Ui, ember: &mut Ember) {
    ui.row(|ui| {
        for (age, name) in AGES.into_iter().enumerate() {
            let color = ember.effect.colors[age];
            if swatch(ui, name, color, ember.age == age) {
                ember.age = age;
            }
        }
    })
    .gap(8.0)
    .width(Length::Fill(1.0));
}

fn swatch(ui: &mut Ui, name: &str, color: Color, chosen: bool) -> bool {
    ui.custom(Role::Button, name)
        .size(Length::Fill(1.0), SWATCH)
        .draw(move |paint: &mut Painter, swatch: &State| {
            let radius = swatch.theme.radius;
            let inset = if chosen {
                3.0
            } else {
                1.0 - swatch.hover_amount
            };
            let inside: Area = swatch.area.shrink(inset);
            paint.rounded(inside, radius - 2.0, color);
            if chosen {
                paint.outline(swatch.area, radius, 1.5, TEXT);
            }
        })
        .clicked()
}
