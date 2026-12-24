//! Four pads that each know whether a finger is on them.

use kroma::{Length, Painter, Role, State, Ui, WHITE};

const PADS: [&str; 4] = ["One", "Two", "Three", "Four"];
const HEIGHT: f32 = 84.0;

/// Shows the pads and says how many are held.
pub(crate) fn pads(ui: &mut Ui) -> usize {
    let mut held = 0;
    ui.row(|ui| {
        for name in PADS {
            let pad = ui
                .custom(Role::Button, name)
                .size(Length::Fill(1.0), HEIGHT);
            if pad.draw(pad_look).pressed() {
                held += 1;
            }
        }
    })
    .width(Length::Fill(1.0));
    held
}

fn pad_look(paint: &mut Painter, pad: &State) {
    let theme = pad.theme;
    let fill = theme.control.mix(theme.accent, pad.press_amount);
    paint.rounded(pad.area, theme.radius, fill);
    paint.text(pad.area, pad.label, theme.text.mix(WHITE, pad.press_amount));
}
