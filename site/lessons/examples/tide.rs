use kroma::{
    Area, Color, Inputs, Painter, Path, Point, Role, Shader, State,
    Style, TextPlace, Theme, Ui, WHITE, rgb,
};

const CHARCOAL: Color = rgb(0x26292b);
const NIGHT: Color = rgb(0x121415);
const YELLOW: Color = rgb(0xffc928);
const BLUE: Color = rgb(0x1273c4);
const DEEP: Color = rgb(0x06245c);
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

/// Light on moving water, for the graphics card to work out.
const WATER: &str = "
    fn shade(spot: Spot) -> vec4f {
        let far = distance(spot.point, values.buoy);
        let ring = sin(far * 0.25 - spot.time * 5.0);
        let ripple = ring * exp(-far / 60.0);
        var place = spot.point / 22.0 + 0.5 * ripple;
        for (var turn = 1.0; turn < 4.0; turn += 1.0) {
            let time = spot.time * 0.5 + turn;
            place.x += 0.6 / turn * sin(turn * place.y + time);
            place.y += 0.6 / turn * cos(turn * place.x + time);
        }
        let light = pow(0.5 + 0.5 * sin(place.x + place.y), 9.0);
        let sea = mix(values.top, values.deep, spot.place.y);
        return vec4f(sea.rgb + 0.35 * light + 0.12 * ripple, 1.0);
    }
";

fn view(ui: &mut Ui, middle: &mut Point, water: &Shader) {
    let button = *middle;
    let water = water.clone();
    ui.custom(Role::Image, "High tide, 2.4 meters")
        .size(WIDTH, HEIGHT)
        .draw(move |paint: &mut Painter, all: &State| {
            paint.moved(all.area.x, all.area.y, |paint| {
                panels(paint, button, &water);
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

fn panels(paint: &mut Painter, button: Point, water: &Shader) {
    let inputs = Inputs::new()
        .set("top", BLUE)
        .set("deep", DEEP)
        .set("buoy", (button.x, button.y));
    paint.shade(&with_room(SEA, button), water, inputs);
    paint.fill(&with_room(CARD, button), WHITE);
    write(paint, 14.0, 22.0, "High tide", NIGHT);
    write(paint, 34.0, 48.0, "2.4 m", NIGHT);
}

/// A line of text on the card, this large and this far down.
fn write(
    paint: &mut Painter,
    size: f32,
    down: f32,
    text: &str,
    color: Color,
) {
    let line = Area::new(CARD.x + 18.0, down, CARD.width, size * 1.2);
    paint.lettered(size, 400.0, |paint| {
        paint.text_at(line, text, color, TextPlace::Start);
    });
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
    let water = Shader::moving(WATER);
    let mut middle = Point::new(196.0, 114.0);
    kroma::app("Tide")
        .theme(theme())
        .size(360.0, 260.0)
        .run(move |ui| view(ui, &mut middle, &water))
}
