use kroma::{BLACK, Color, Style, Theme, Ui, WHITE, rgb};

const CHARCOAL: Color = rgb(0x26292b);
const YELLOW: Color = rgb(0xffc928);

fn theme() -> Theme {
    let mut theme = Theme::dark().accent(YELLOW).radius(20.0);
    theme.background = CHARCOAL;
    theme
}

fn slab() -> Style {
    let side = YELLOW.mix(BLACK, 0.4);
    Style::new()
        .font_size(22.0)
        .padding(40.0, 18.0)
        .radius(14.0)
        .shadow(side, 8.0, 0.0)
        .hovered(|style| style.fill(YELLOW.mix(WHITE, 0.3)))
        .pressed(|style| style.shadow(side, 3.0, 0.0))
}

fn view(ui: &mut Ui, dives: &mut u32) {
    if ui.main_button("Dive").style(slab()).clicked() {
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
