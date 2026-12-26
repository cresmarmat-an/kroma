use kroma::{
    Area, Color, Painter, Path, Role, State, Style, Theme, Ui, WHITE,
    rgb,
};

const CHARCOAL: Color = rgb(0x26292b);
const NIGHT: Color = rgb(0x121415);
const YELLOW: Color = rgb(0xffc928);
/// Between two panels, and around the button.
const GAP: f32 = 12.0;
/// How softly a cut meets the side of a panel.
const LIP: f32 = 18.0;
/// Of the button.
const RADIUS: f32 = 44.0;

/// Where everything goes, inside the space around it.
const PLACE: Area = Area::new(0.0, 0.0, 328.0, 228.0);
/// The middle of the button.
const CORNER: (f32, f32) = (284.0, 44.0);

fn view(ui: &mut Ui) {
    ui.custom(Role::Image, "Tide")
        .size(PLACE.width, PLACE.height)
        .draw(|paint: &mut Painter, all: &State| {
            paint.moved(all.area.x, all.area.y, panel);
        });
    ui.at(CORNER.0 - RADIUS, CORNER.1 - RADIUS, |ui| {
        ui.custom(Role::Button, "Sail")
            .size(RADIUS * 2.0, RADIUS * 2.0)
            .draw(round);
    });
}

/// A panel with room for the button.
fn panel(paint: &mut Painter) {
    let button = Path::circle(CORNER, RADIUS);
    let panel = Path::rounded(PLACE, [26.0; 4]);
    paint.fill(&panel.cut(&button, GAP, LIP), WHITE);
}

/// The button, which gives a little when it is pressed.
fn round(paint: &mut Painter, button: &State) {
    let radius = RADIUS - 2.0 * button.press_amount;
    let color = YELLOW.mix(WHITE, 0.4 * button.hover_amount);
    paint.circle(button.area.center(), radius, color);
    paint.lettered(18.0, 600.0, |paint| {
        paint.text(button.area, button.label, NIGHT);
    });
}

fn theme() -> Theme {
    let window = Style::new().padding(16.0, 16.0);
    let mut theme = Theme::dark().control("window", window);
    theme.background = CHARCOAL;
    theme
}

fn main() -> kroma::Result {
    kroma::app("Tide")
        .theme(theme())
        .size(360.0, 260.0)
        .run(view)
}
