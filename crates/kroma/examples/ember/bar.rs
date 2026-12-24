//! The bar at the top: the open effect, the play buttons and the way out.

use kroma::{Length, Painter, Role, State, Style, TextPlace, Ui};

use crate::app::{Ember, LENGTH};
use crate::colors::{EMBER, PANEL, QUIET, RAISED, TEXT};
use crate::parts::{Icon, SEMIBOLD, icon_button};

const TAB: f32 = 150.0;

pub fn bar(ui: &mut Ui, ember: &mut Ember) {
    ui.row(|ui| {
        ui.custom(Role::Heading, "Ember").size(74.0, 24.0).draw(
            |paint: &mut Painter, mark: &State| {
                let mut icon = mark.area.shrink(4.0);
                icon.width = icon.height;
                Icon::Spark.draw(paint, icon, EMBER);
                paint.lettered(14.0, 700.0, |paint| {
                    paint.text_at(
                        mark.area.across(24.0).down(2.0),
                        "Ember",
                        TEXT,
                        TextPlace::Start,
                    );
                });
            },
        );
        tab(ui, &format!("{}.fx", ember.name));
        ui.spacer();
        if icon_button(ui, "Back to the start", Icon::Back, false) {
            ember.time = 0.0;
        }
        let (label, icon) = if ember.is_playing() {
            ("Pause", Icon::Pause)
        } else {
            ("Play", Icon::Play)
        };
        if icon_button(ui, label, icon, true) {
            ember.play_or_pause();
        }
        ui.text(format!("{:05.2} / {LENGTH:05.2} s", ember.time))
            .style(Style::new().text(QUIET))
            .width(92.0);
        ui.spacer();
        if ember.exported {
            ui.quiet_text("Exported just now");
        }
        if ui.main_button("Export").clicked() {
            ember.exported = true;
        }
    })
    .padding(8.0)
    .style(Style::new().fill(PANEL))
    .width(Length::Fill(1.0))
    .height(Length::Fill(1.0));
}

fn tab(ui: &mut Ui, name: &str) {
    let words = name.to_owned();
    ui.custom(Role::Text, name)
        .size(TAB, 28.0)
        .draw(move |paint: &mut Painter, tab: &State| {
            paint.rounded(tab.area, tab.theme.radius, RAISED);
            paint.circle((tab.area.x + 14.0, tab.area.center().y), 3.5, EMBER);
            paint.lettered(12.0, SEMIBOLD, |paint| {
                let place = tab.area.across(26.0).down(5.5);
                paint.text_at(place, &words, TEXT, TextPlace::Start);
            });
        });
}
