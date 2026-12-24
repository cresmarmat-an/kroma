//! A hundred thousand rows, a log that follows its end, and cards that scroll across.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use kroma::{Length, Look, Painter, State, TextPlace};

fn main() -> kroma::Result {
    let mut chosen = 0;
    let mut log = vec!["Started".to_owned()];
    kroma::app("Lists").size(760.0, 520.0).run(move |ui| {
        ui.row(|ui| {
            ui.list(100_000, 36.0, |ui, index| {
                let row = ui
                    .button(format!("Item {index}"))
                    .look(row_look(index == chosen))
                    .width(Length::Fill(1.0));
                if row.clicked() {
                    chosen = index;
                    log.push(format!("Chose item {index}"));
                }
            });
            ui.column(|ui| {
                ui.heading("Log");
                ui.scroll(|ui| {
                    for line in &log {
                        ui.text(line);
                    }
                })
                .follow_end();
            })
            .width(Length::Fill(1.0))
            .height(Length::Fill(1.0));
        })
        .gap(24.0)
        .width(Length::Fill(1.0))
        .height(Length::Fill(1.0));
        ui.scroll_across(|ui| {
            for number in 1..=12 {
                ui.card(|ui| {
                    ui.heading(format!("Card {number}"));
                    ui.quiet_text("Scrolls sideways");
                });
            }
        });
    })
}

/// Words on the left, on a background that shows what is chosen.
fn row_look(chosen: bool) -> impl Look {
    move |paint: &mut Painter, row: &State| {
        let accent = row.theme.accent;
        let shown = if chosen { 1.0 } else { 0.35 * row.hover_amount };
        paint.rounded(row.area, 6.0, accent.alpha(shown));
        let color = if chosen {
            accent.readable_text()
        } else {
            row.theme.text
        };
        paint.text_at(row.content(), row.label, color, TextPlace::Start);
    }
}
