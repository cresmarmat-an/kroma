//! One counter with two buttons that look nothing alike and work the same.

use kroma::{BLACK, Color, Painter, State, Ui, WHITE, rgb};

const INK: Color = rgb(0x1a1423);
const GOLD: Color = rgb(0xffc857);
const DEPTH: f32 = 4.0;

pub(crate) fn counter(ui: &mut Ui, count: &mut i32) {
    ui.card(|ui| {
        ui.heading(format!("Count: {count}"));
        ui.row(|ui| {
            if ui.main_button("Add one").clicked() {
                *count += 1;
            }
            if ui.button("Add one too").look(block).clicked() {
                *count += 1;
            }
            if ui.button("Start over").clicked() {
                *count = 0;
            }
        })
        .gap(16.0);
        ui.quiet_text("Mouse, finger, or Tab with Space and Enter: all buttons should agree.");
    });
}

/// A block from an old game, which sinks into its own shadow.
fn block(paint: &mut Painter, button: &State) {
    let face = button.area.down(if button.pressed { DEPTH } else { 0.0 });
    paint.rect(button.area.down(DEPTH), INK);
    paint.rect(
        face,
        if button.hovered {
            GOLD.mix(WHITE, 0.3)
        } else {
            GOLD
        },
    );
    paint.text(face, button.label, BLACK);
}
