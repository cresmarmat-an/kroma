use kroma::{
    Area, Color, Painter, Path, Point, Role, State, Style, Theme, Ui,
    WHITE, rgb,
};

const CHARCOAL: Color = rgb(0x26292b);
const NIGHT: Color = rgb(0x121415);
const YELLOW: Color = rgb(0xffc928);
const BLUE: Color = rgb(0x0b3d91);
/// Between two panels, and around the button.
const GAP: f32 = 12.0;
/// How softly a cut meets the side of a panel.
const LIP: f32 = 18.0;
/// Of the button.
const RADIUS: f32 = 44.0;

/// Where everything goes, inside the space around it.
const WIDTH: f32 = 328.0;
const HEIGHT: f32 = 228.0;
const SEA: Area = Area::new(0.0, 0.0, 190.0, HEIGHT);
const CARD: Area = Area::new(202.0, 0.0, 126.0, HEIGHT);

fn view(ui: &mut Ui, middle: &mut Point) {
    let button = *middle;
    ui.custom(Role::Image, "High tide, 2.4 meters")
        .size(WIDTH, HEIGHT)
        .draw(move |paint: &mut Painter, all: &State| {
            paint.moved(all.area.x, all.area.y, |paint| {
                panels(paint, button);
            });
        });
    ui.at(middle.x - RADIUS, middle.y - RADIUS, |ui| {
        let button = ui
            .custom(Role::Button, "Sail")
            .size(RADIUS * 2.0, RADIUS * 2.0)
            .movable();
        let moved = button.moved();
        middle.x = (middle.x + moved.x).clamp(RADIUS, WIDTH - RADIUS);
        middle.y =
            (middle.y + moved.y).clamp(RADIUS, HEIGHT - RADIUS);
        button.draw(round);
    });
}

/// Two panels with room for the button, wherever it is.
fn panels(paint: &mut Painter, button: Point) {
    paint.fill(&with_room(SEA, button), BLUE);
    paint.fill(&with_room(CARD, button), WHITE);
}

fn with_room(panel: Area, button: Point) -> Path {
    let button = Path::circle(button, RADIUS);
    Path::rounded(panel, [26.0; 4]).cut(&button, GAP, LIP)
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
    let mut middle = Point::new(196.0, 114.0);
    kroma::app("Tide")
        .theme(theme())
        .size(360.0, 260.0)
        .run(move |ui| view(ui, &mut middle))
}
