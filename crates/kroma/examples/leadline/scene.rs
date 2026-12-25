//! The big photo behind the water, with what is written on it.

use std::rc::Rc;

use kroma::{Area, Fill, Grid, Inputs, Painter, Path, Point, Role, Shader, Ui, rgb};

use crate::art::brush::{at, soft};
use crate::ink::{LIGHT, MEDIUM, NORMAL, SEMIBOLD, Side, WHITE, YELLOW, write};
use crate::layout::SCENE_AREA;
use crate::place::{PLACES, Place};
use crate::sheet::{Going, Sheet, on};

/// What the water looks like at one moment.
#[derive(Clone)]
pub struct Surface {
    pub shader: Shader,
    pub waves: Grid,
    /// The time of the long waves. It stands still while they are switched off.
    pub time: f32,
    /// How much the long waves show, from 0 to 1.
    pub swell: f32,
    /// Where the torch points, if it is on.
    pub torch: Option<Point>,
    pub shows_credits: bool,
}

/// What the user did to the water.
pub struct Touched {
    /// Where the mouse is over it, on the sheet.
    pub at: Option<Point>,
    pub splashed: bool,
}

pub fn add(ui: &mut Ui, sheet: &Rc<Sheet>, surface: Surface) -> Touched {
    let area = SCENE_AREA;
    let mut touched = Touched {
        at: None,
        splashed: false,
    };
    ui.at(area.x, area.y, |ui| {
        let mut water = ui
            .custom(Role::Button, "Make a wave")
            .size(area.width, area.height);
        touched.at = water
            .hovered_at()
            .map(|point| at(point.x + area.x, point.y + area.y));
        let form = sheet.panels.scene.clone().moved(-area.x, -area.y);
        touched.splashed = water
            .draw(on(sheet, move |paint, sheet, _| {
                draw(paint, sheet, &surface)
            }))
            .form(form)
            .clicked();
    });
    touched
}

fn draw(paint: &mut Painter, sheet: &Sheet, surface: &Surface) {
    let form = &sheet.panels.scene;
    paint.shade(form, &surface.shader, inputs(sheet, surface));
    write(
        paint,
        (18.0, 40.0),
        "leadline",
        (26.0, SEMIBOLD),
        WHITE,
        Side::Left,
    );
    // The words of the place before go first, and then the new ones come.
    let (place, shown) = if sheet.change < 0.5 {
        (&PLACES[sheet.former[0]], 1.0 - sheet.change * 2.0)
    } else {
        (sheet.place(), sheet.change * 2.0 - 1.0)
    };
    paint.faded(shown, |paint| {
        title(paint, form, sheet, place);
        sights(paint, sheet, place);
        let dark = rgb(0x020a1c);
        let low = Area::new(
            SCENE_AREA.x,
            SCENE_AREA.bottom() - 96.0,
            SCENE_AREA.width,
            96.0,
        );
        paint.fill(
            form,
            Fill::straight(90.0, [(0.0, dark.alpha(0.0)), (1.0, dark.alpha(0.55))]).over(low),
        );
        if !surface.shows_credits {
            let lower = SCENE_AREA.bottom() - 20.0;
            let color = WHITE.alpha(0.86);
            write(
                paint,
                (SCENE_AREA.right() - 24.0, lower),
                place.credit,
                (11.0, NORMAL),
                color,
                Side::Right,
            );
        }
    });
    if surface.shows_credits {
        credits(paint);
    }
}

/// Everything the shader works with. The names are the ones it uses.
fn inputs(sheet: &Sheet, surface: &Surface) -> Inputs {
    let (place, former) = (sheet.place(), &PLACES[sheet.former[0]]);
    let [first, second, third] = place
        .beats
        .map(|[x, y, reach, strength]| [x - SCENE_AREA.x, y - SCENE_AREA.y, reach, strength]);
    let torch = surface.torch.map_or([0.0; 4], |point| {
        [point.x - SCENE_AREA.x, point.y - SCENE_AREA.y, 1.0, 0.0]
    });
    Inputs::new()
        .over(SCENE_AREA)
        .set("time", surface.time)
        .set("swell", surface.swell)
        .set("sunk", sheet.sunk())
        .set("mix", sheet.change)
        .set("sea", place.sea)
        .set("torch", torch)
        .set("first", first)
        .set("second", second)
        .set("third", third)
        .image_over("photo", &sheet.photos[sheet.order[0]], place.crops.scene)
        .image_over("former", &sheet.photos[sheet.former[0]], former.crops.scene)
        .grid("waves", &surface.waves)
}

fn title(paint: &mut Painter, form: &Path, sheet: &Sheet, place: &Place) {
    let deep = rgb(0x020a2c);
    // Thinner and thinner like fog, so nobody sees where it ends.
    let fog = [
        (0.0, 0.66),
        (0.2, 0.61),
        (0.4, 0.45),
        (0.6, 0.24),
        (0.8, 0.07),
        (1.0, 0.0),
    ];
    let shade = Fill::outward(fog.map(|(at, strength)| (at, deep.alpha(strength))))
        .over(Area::new(-360.0, -200.0, 1140.0, 860.0));
    paint.fill(form, shade);
    let depth = sheet.depth(place.depth_at(sheet.dive.way), 1);
    let line = match sheet.dive.going {
        Going::Nowhere => place.date.to_owned(),
        Going::Down => format!("{depth}, going down"),
        Going::AtTheBottom => format!("{depth}, the deepest point"),
        Going::Up => format!("{depth}, coming up"),
    };
    let color = if sheet.is_diving() {
        YELLOW
    } else {
        WHITE.alpha(0.92)
    };
    write(
        paint,
        (48.0, 114.0),
        &line,
        (14.0, MEDIUM),
        color,
        Side::Left,
    );
    write(
        paint,
        (44.0, 172.0),
        place.title[0],
        (78.0, LIGHT),
        WHITE,
        Side::Left,
    );
    write(
        paint,
        (44.0, 250.0),
        place.title[1],
        (78.0, LIGHT),
        WHITE,
        Side::Left,
    );
    for (row, words) in place.words.iter().enumerate() {
        let y = 316.0 + row as f32 * 19.0;
        write(
            paint,
            (48.0, y),
            words,
            (13.5, NORMAL),
            WHITE.alpha(0.92),
            Side::Left,
        );
    }
}

/// What can be seen and how deep, beside the thing itself.
fn sights(paint: &mut Painter, sheet: &Sheet, place: &Place) {
    const ELBOW: f32 = 60.0;
    for sight in &place.sights {
        let (x, y) = sight.at;
        let top = y - ELBOW * 0.4;
        let line = Path::new()
            .move_to((x, y))
            .line_to((x + ELBOW * 0.4, top))
            .line_to((x + ELBOW, top));
        paint.stroke(&line, 1.25, WHITE.alpha(0.85));
        paint.circle((x, y), 4.0, YELLOW);
        let left = x + ELBOW + 8.0;
        let depth = sheet.depth(sight.meters, 0);
        // A soft shade keeps the words apart from whatever is behind them.
        let mut width = 0.0;
        paint.lettered(11.5, NORMAL, |paint| {
            width = paint.text_size(sight.name).width
        });
        let shade = Area::new(left - 34.0, top - 42.0, width + 68.0, 82.0);
        paint.fill(
            &Path::rounded(shade, [0.0; 4]),
            soft(rgb(0x020a1c).alpha(0.62)),
        );
        write(
            paint,
            (left, top - 8.0),
            &depth,
            (17.0, MEDIUM),
            WHITE,
            Side::Left,
        );
        write(
            paint,
            (left, top + 9.0),
            sight.name,
            (11.5, NORMAL),
            WHITE.alpha(0.9),
            Side::Left,
        );
    }
}

/// Who made the photos, for all three at once.
fn credits(paint: &mut Painter) {
    let card = Area::new(
        SCENE_AREA.right() - 338.0,
        SCENE_AREA.bottom() - 192.0,
        314.0,
        168.0,
    );
    paint.rounded(card, 16.0, rgb(0x071026).alpha(0.86));
    let left = card.x + 20.0;
    write(
        paint,
        (left, card.y + 26.0),
        "The photos",
        (14.0, SEMIBOLD),
        WHITE,
        Side::Left,
    );
    for (row, place) in PLACES.iter().enumerate() {
        let y = card.y + 56.0 + row as f32 * 34.0;
        write(
            paint,
            (left, y),
            place.name,
            (12.0, MEDIUM),
            WHITE,
            Side::Left,
        );
        let credit = place.credit.trim_start_matches("Photo: ");
        write(
            paint,
            (left, y + 15.0),
            credit,
            (11.5, NORMAL),
            WHITE.alpha(0.78),
            Side::Left,
        );
    }
}

/// The program that draws the water. The app counts the time for it, so it can be stopped.
pub fn shader() -> Shader {
    Shader::new(include_str!("water.wgsl"))
}
