//! Small text in both fonts, where blur shows first.

use kroma::{Painter, Role, SYSTEM_FONT, State, Style, TextPlace, Ui};

const SIZES: [f32; 5] = [11.0, 13.0, 15.0, 18.0, 24.0];
const WORDS: &str = "Illuminated 0123 agree";
const SCALE_LABEL: &str = "Screen scale";

pub(crate) fn samples(ui: &mut Ui) {
    let system = ui.theme().clone().font(SYSTEM_FONT);
    ui.custom(Role::Text, SCALE_LABEL)
        .size(180.0, 20.0)
        .draw(scale);
    lines(ui, "Kroma's font");
    ui.themed(&system, |ui| lines(ui, "This system's font"));
}

fn lines(ui: &mut Ui, title: &str) {
    ui.quiet_text(title);
    for size in SIZES {
        ui.text(format!("{size} px  {WORDS}"))
            .style(Style::new().font_size(size));
    }
}

/// Text looks different at each scale, so a picture of this screen should say which one it shows.
fn scale(paint: &mut Painter, state: &State) {
    let percent = 100.0 / paint.pixel();
    let words = format!("{SCALE_LABEL}: {percent:.0} %");
    paint.text_at(state.area, &words, state.theme.text_quiet, TextPlace::Start);
}
