//! The presets on the left, with a field to find one.

use kroma::{Align, Area, Fill, Length, Painter, Point, Role, State, Style, TextPlace, Ui};

use crate::app::Ember;
use crate::colors::{EDGE, EMBER, PANEL, QUIET, RAISED, TEXT};
use crate::effect::{PRESETS, Preset};
use crate::parts::{Icon, SMALL, title};

const ROW: f32 = 50.0;
const THUMBNAIL: f32 = 36.0;

pub fn library(ui: &mut Ui, ember: &mut Ember) {
    let wanted = ember.search.to_lowercase();
    let found: Vec<usize> = (0..PRESETS.len())
        .filter(|&preset| matches(&PRESETS[preset], &wanted))
        .collect();
    ui.column(|ui| {
        ui.row(|ui| {
            title(ui, "Presets");
            ui.spacer();
            ui.quiet_text(format!("{} of {}", found.len(), PRESETS.len()));
        })
        .width(Length::Fill(1.0));
        ui.text_field("Find a preset", &mut ember.search)
            .hint("Find a preset")
            .style(Style::new().padding(30.0, 6.0))
            .width(Length::Fill(1.0))
            .look(|paint: &mut Painter, field: &State| {
                let edge = if field.focused { EMBER } else { EDGE };
                paint.rounded(field.area, field.theme.radius, RAISED);
                paint.outline(field.area, field.theme.radius, 1.0, edge);
                let icon = Area::new(field.area.x + 10.0, field.area.center().y - 6.0, 12.0, 12.0);
                Icon::Search.draw(paint, icon, QUIET);
                paint.field(field);
            });
    })
    .gap(10.0)
    .padding(12.0)
    .style(Style::new().fill(PANEL))
    .align(Align::Stretch)
    .width(Length::Fill(1.0));
    ui.list(found.len(), ROW, |ui, place| {
        let preset = found[place];
        if entry(ui, &PRESETS[preset], preset == ember.preset) {
            ember.choose(preset);
        }
    })
    .style(Style::new().fill(PANEL));
}

fn matches(preset: &Preset, wanted: &str) -> bool {
    preset.name.to_lowercase().contains(wanted) || preset.kind.to_lowercase().contains(wanted)
}

fn entry(ui: &mut Ui, preset: &'static Preset, chosen: bool) -> bool {
    ui.custom(Role::Button, preset.name)
        .size(Length::Fill(1.0), ROW - 4.0)
        .draw(move |paint: &mut Painter, entry: &State| {
            let area = entry.area;
            let light = if chosen {
                1.0
            } else {
                0.55 * entry.hover_amount
            };
            paint.rounded(area, entry.theme.radius, RAISED.alpha(light));
            if chosen {
                paint.rounded(
                    Area::new(area.x, area.y + 10.0, 3.0, area.height - 20.0),
                    1.5,
                    EMBER,
                );
            }
            let picture = Area::new(area.x + 10.0, area.y + 5.0, THUMBNAIL, THUMBNAIL);
            draw_thumbnail(paint, picture, preset);
            let words = area.across(THUMBNAIL + 20.0);
            paint.text_at(words.down(6.0), preset.name, TEXT, TextPlace::Start);
            paint.lettered(SMALL, 400.0, |paint| {
                paint.text_at(words.down(23.0), preset.kind, QUIET, TextPlace::Start);
            });
        })
        .clicked()
}

/// A drop of the preset's colors, brightest at the bottom like a flame.
fn draw_thumbnail(paint: &mut Painter, area: Area, preset: &Preset) {
    let [core, flame, edge, smoke] = preset.effect().colors;
    let back = Fill::gradient(smoke.alpha(0.55), smoke.alpha(0.95), 90.0);
    paint.rounded(area, 8.0, back);
    let heart = Fill::outward([
        (0.0, core),
        (0.32, flame),
        (0.7, edge.alpha(0.75)),
        (1.0, edge.alpha(0.0)),
    ]);
    paint.clipped(area, 8.0, |paint| {
        let center = Point::new(area.center().x, area.bottom() - area.height * 0.3);
        paint.circle(center, area.width * 0.62, heart);
    });
}
