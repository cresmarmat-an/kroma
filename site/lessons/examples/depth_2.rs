use kroma::{Color, Theme, Ui, rgb};

const CHARCOAL: Color = rgb(0x26292b);
const YELLOW: Color = rgb(0xffc928);

fn theme() -> Theme {
    let mut theme = Theme::dark().accent(YELLOW).radius(20.0);
    theme.background = CHARCOAL;
    theme
}

fn view(ui: &mut Ui, dives: &mut u32) {
    if ui.main_button("Dive").clicked() {
        *dives += 1;
    }
}

fn main() -> kroma::Result {
    let mut dives = 0;
    kroma::app("Dive")
        .theme(theme())
        .size(360.0, 220.0)
        .run(move |ui| view(ui, &mut dives))
}
