/*!
    A reading ruler for the screen. It dims everything but the lines you read, in whatever program
    they are, and you drag it down the page by its wooden grip.

    Three windows share the same data: an ordinary one, a see-through layer over the whole screen
    that no click ever stops at, and the grip, which only takes clicks on its wood.
*/

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use kroma::{
    Area, Color, Fill, Length, Painter, Path, Point, Role, Screen, Shadow, State, Stroke, Style,
    TextPlace, Theme, Ui, Window, rgb,
};

const PAPER: Color = rgb(0xf3efe4);
const INK: Color = rgb(0x2b2a26);
const PENCIL: Color = rgb(0xb8402a);
const WOOD: Color = rgb(0xe3b260);
const DARK_WOOD: Color = rgb(0xb57d33);
/// What lies over everything that isn't read right now.
const SHADE: Color = rgb(0x1d1b17);

/// The film over the lines, for eyes that read better on a color.
const FILMS: [(&str, Color); 4] = [
    ("No film", rgb(0xffffff)),
    ("Lemon", rgb(0xf7dc4b)),
    ("Sky", rgb(0x63b7e6)),
    ("Rose", rgb(0xef8fa3)),
];
const FILM_STRENGTH: f32 = 0.24;

/// The window of the grip, with room for its shadow.
const GRIP_SIDE: f32 = 120.0;
const GRIP: Area = Area::new(26.0, 30.0, 68.0, 52.0);
/// Where the grip starts, from the corner of the screen.
const START: Point = Point::new(56.0, 220.0);
/// How far one centimeter of the drawn ruler is.
const CENTIMETER: f32 = 38.0;

struct Ruler {
    on: bool,
    /// Whether the user put it aside for a moment, by clicking on the grip.
    rests: bool,
    height: f32,
    dimmed: f32,
    film: usize,
    /// The screen that the grip is on, and where on it.
    screen: Option<Screen>,
    place: Point,
    /// Whether this computer can show what is behind a window.
    works: bool,
}

fn main() -> kroma::Result {
    let mut ruler = Ruler {
        on: true,
        rests: false,
        height: 72.0,
        dimmed: 0.6,
        film: 1,
        screen: None,
        place: START,
        works: true,
    };
    kroma::app("Reading ruler")
        .size(420.0, 388.0)
        .theme(theme())
        .window(|window| window.resizable(false))
        .run(move |ui| {
            settings(ui, &mut ruler);
            layer(ui, &mut ruler);
            grip(ui, &mut ruler);
        })
}

fn theme() -> Theme {
    let mut theme = Theme::light()
        .accent(PENCIL)
        .radius(4.0)
        .control("window", Style::new().padding(28.0, 24.0));
    theme.background = PAPER;
    theme.text = INK;
    theme.outline = rgb(0xc9c0aa);
    theme
}

/// The ordinary window.
fn settings(ui: &mut Ui, ruler: &mut Ruler) {
    ui.custom(Role::Image, "A wooden ruler")
        .size(364.0, 46.0)
        .draw(|paint: &mut Painter, state: &State| wood(paint, state.area));
    ui.toggle("Lay the ruler on the screen", &mut ruler.on);
    ui.text(format!("It shows {:.0} points", ruler.height));
    ui.slider("How much it shows", &mut ruler.height, 24.0..=240.0)
        .width(Length::Fill(1.0));
    ui.text(format!("The rest is {:.0}% dimmed", ruler.dimmed * 100.0));
    ui.slider("How dim the rest is", &mut ruler.dimmed, 0.0..=0.9)
        .width(Length::Fill(1.0));
    ui.radio_group(|ui| {
        ui.row(|ui| {
            for (index, (name, _)) in FILMS.iter().enumerate() {
                ui.radio(name, &mut ruler.film, index);
            }
        });
    });
    ui.quiet_text(if ruler.works {
        "Drag the wooden grip to the line you read. A click on it puts the ruler aside. Everything \
         below the ruler works as always."
    } else {
        "This desktop can't show what is behind a window, so the ruler would cover everything."
    });
}

/// Covers the screen, and lets every click through.
fn layer(ui: &mut Ui, ruler: &mut Ruler) {
    let Some(screen) = ruler
        .screen
        .clone()
        .or_else(|| ui.screens().first().cloned())
    else {
        return;
    };
    let window = Window::new("Reading ruler, the layer")
        .covers(&screen)
        .transparent(true)
        .click_through(true)
        .on_top(true)
        .in_taskbar(false)
        .focused(false);
    let mut on = ruler.on && !ruler.rests;
    ui.window(window, &mut on, |ui| {
        if !ui.is_see_through() {
            ruler.works = false;
            ruler.on = false;
            ui.close_window();
            return;
        }
        ui.margin(0.0);
        let middle = ruler.place.y + GRIP.center().y;
        let (height, dimmed) = (ruler.height, ruler.dimmed);
        let film = FILMS[ruler.film].1;
        let size = ui.window_size();
        ui.custom(Role::Image, "The ruler")
            .size(size.width, size.height)
            .draw(move |paint: &mut Painter, state: &State| {
                let Area { width, .. } = state.area;
                let top = middle - height / 2.0;
                let line = Area::new(0.0, top, width, height);
                let shade = SHADE.alpha(dimmed);
                paint.rect(Area::new(0.0, 0.0, width, top.max(0.0)), shade);
                let below = (state.area.height - line.bottom()).max(0.0);
                paint.rect(Area::new(0.0, line.bottom(), width, below), shade);
                if film != FILMS[0].1 {
                    paint.rect(line, film.alpha(FILM_STRENGTH));
                }
                paint.rect(Area::new(0.0, line.bottom(), width, 2.0), PENCIL);
            });
    });
}

/// The piece of wood that moves the ruler. Beside it, clicks go to what is behind.
fn grip(ui: &mut Ui, ruler: &mut Ruler) {
    let window = Window::new("Reading ruler, the grip")
        .size(GRIP_SIDE, GRIP_SIDE)
        .position(START.x, START.y)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .click_through_gaps(true)
        .on_top(true)
        .in_taskbar(false)
        .focused(false);
    ui.window(window, &mut ruler.on, |ui| {
        ui.margin(0.0);
        ruler.screen = ui.screen();
        let place = ui.window_position();
        ruler.place = place.unwrap_or(ruler.place);
        let form = grip_form();
        let control = ui
            .custom(Role::Button, "Move the ruler, or put it aside")
            .size(GRIP_SIDE, GRIP_SIDE)
            .movable();
        let moved = control.moved();
        if control.clicked() {
            ruler.rests = !ruler.rests;
        }
        let rests = ruler.rests;
        let drawn = form.clone();
        control
            .draw(move |paint: &mut Painter, state: &State| draw_grip(paint, &drawn, state, rests))
            .form(form);
        if place.is_none() {
            // Wayland doesn't say where the grip is, so there it pulls the ruler from afar.
            ruler.place.y += moved.y;
        } else if moved != Point::default() {
            ui.start_window_drag();
        }
    });
}

/// A tab that points to the lines, with a hollow for the finger.
fn grip_form() -> Path {
    let Area {
        x,
        y,
        width,
        height,
    } = GRIP;
    let (right, bottom) = (x + width, y + height);
    let middle = y + height / 2.0;
    let round = 12.0;
    Path::new()
        .move_to((x + round, y))
        .line_to((right - 26.0, y))
        .curve_to(
            (right - 12.0, y),
            (right - 10.0, middle - 8.0),
            (right, middle),
        )
        .curve_to(
            (right - 10.0, middle + 8.0),
            (right - 12.0, bottom),
            (right - 26.0, bottom),
        )
        .line_to((x + round, bottom))
        .bend_to((x, bottom), (x, bottom - round))
        .curve_to(
            (x + 7.0, middle + 8.0),
            (x + 7.0, middle - 8.0),
            (x, y + round),
        )
        .bend_to((x, y), (x + round, y))
        .close()
}

fn draw_grip(paint: &mut Painter, form: &Path, state: &State, rests: bool) {
    let lifted = 1.0 - state.press_amount;
    paint.shadow_of(
        form,
        Shadow {
            color: INK.alpha(0.45),
            drop: 3.0 + 3.0 * lifted,
            blur: 8.0 + 10.0 * lifted,
        },
    );
    let light = WOOD.mix(rgb(0xf4cf8c), state.hover_amount);
    let grain = Fill::gradient(light, light.mix(DARK_WOOD, 0.35), 90.0);
    paint.fill(form, grain);
    paint.stroke(form, 1.0, DARK_WOOD.alpha(0.8));
    let middle = GRIP.center();
    // Three grooves to hold on to. When the ruler rests, they are left out for a pencil cross.
    if rests {
        for (from, to) in [((-7.0, -7.0), (7.0, 7.0)), ((-7.0, 7.0), (7.0, -7.0))] {
            let at = |(x, y): (f32, f32)| (middle.x + x - 4.0, middle.y + y);
            paint.line(at(from), at(to), 3.0, PENCIL);
        }
    } else {
        for step in [-8.0, 0.0, 8.0] {
            let x = middle.x - 4.0 + step;
            let groove = Path::new()
                .move_to((x, middle.y - 9.0))
                .line_to((x, middle.y + 9.0));
            paint.stroke(&groove, Stroke::new(2.0), DARK_WOOD);
        }
    }
    if state.focused {
        paint.stroke(form, 2.5, PENCIL);
    }
}

/// A ruler with a line every millimeter, as they lie on desks at school.
fn wood(paint: &mut Painter, area: Area) {
    let light = rgb(0xf0ca85);
    paint.shadow(
        area,
        3.0,
        Shadow {
            color: INK.alpha(0.3),
            drop: 2.0,
            blur: 6.0,
        },
    );
    paint.rounded(area, 3.0, Fill::gradient(light, WOOD, 90.0));
    paint.outline(area, 3.0, 1.0, DARK_WOOD.alpha(0.7));
    let millimeters = ((area.width - 24.0) / CENTIMETER * 10.0) as usize;
    for millimeter in 0..=millimeters {
        let x = area.x + 12.0 + millimeter as f32 * CENTIMETER / 10.0;
        let length = match millimeter % 10 {
            0 => 15.0,
            5 => 11.0,
            _ => 7.0,
        };
        let line = Area::new(x - 0.5, area.y, 1.0, length);
        paint.rect(line, INK.alpha(0.75));
        if millimeter % 10 == 0 {
            let words = Area::new(x - 12.0, area.y + 17.0, 24.0, 16.0);
            let number = (millimeter / 10).to_string();
            paint.text_at(words, &number, INK, TextPlace::Center);
        }
    }
}
