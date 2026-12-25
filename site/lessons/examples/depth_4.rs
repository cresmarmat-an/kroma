use kroma::{
    Color, Painter, Path, Point, Role, State, Style, Theme, Ui, rgb,
};

const CHARCOAL: Color = rgb(0x26292b);
const NIGHT: Color = rgb(0x121415);
const YELLOW: Color = rgb(0xffc928);
const RADIUS: f32 = 44.0;

fn theme() -> Theme {
    let window = Style::new().padding(16.0, 16.0);
    let mut theme = Theme::dark().control("window", window);
    theme.background = CHARCOAL;
    theme
}

/// A round button to move around, and a panel that makes way.
fn view(ui: &mut Ui, middle: &mut Point) {
    let circle = Path::circle(*middle, RADIUS);
    ui.custom(Role::Image, "Panel").size(328.0, 188.0).draw(
        move |paint: &mut Painter, panel: &State| {
            let circle =
                circle.clone().moved(panel.area.x, panel.area.y);
            let panel = Path::rounded(panel.area, [26.0; 4]);
            paint.fill(&panel.cut(&circle, 12.0, 18.0), NIGHT);
        },
    );
    let (x, y) = (middle.x - RADIUS, middle.y - RADIUS);
    ui.at(x, y, |ui| {
        let button = ui
            .custom(Role::Button, "Dive")
            .size(RADIUS * 2.0, RADIUS * 2.0)
            .movable();
        middle.x += button.moved().x;
        middle.y += button.moved().y;
        button.draw(|paint: &mut Painter, button: &State| {
            paint.circle(button.area.center(), RADIUS, YELLOW);
            paint.lettered(18.0, 600.0, |paint| {
                paint.text(button.area, button.label, NIGHT);
            });
        });
    });
}

fn main() -> kroma::Result {
    let mut middle = Point::new(284.0, 44.0);
    kroma::app("Dive")
        .theme(theme())
        .size(360.0, 220.0)
        .run(move |ui| view(ui, &mut middle))
}
