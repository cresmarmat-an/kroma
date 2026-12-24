//! A torn ticket that lies at an angle, with a working button on it.

use kroma::{Area, Fill, Painter, Path, Role, State, Stroke, Style, Ui};

use crate::{NIGHT, ROSE, SUN, WHITE, rgb};

const WIDTH: f32 = 176.0;
const HEIGHT: f32 = 150.0;
const TILT: f32 = 9.0;
/// How far down the ticket would be torn, and the size of the notches there.
const TEAR: f32 = 78.0;
const NOTCH: f32 = 10.0;
const ROUND: f32 = 18.0;

pub fn ticket(ui: &mut Ui, launches: &mut u32) {
    let count = *launches;
    ui.column(|ui| {
        ui.at(0.0, 0.0, |ui| {
            ui.custom(Role::Text, format!("Launches: {count}"))
                .size(WIDTH, HEIGHT)
                .draw(move |paint: &mut Painter, ticket: &State| draw(paint, ticket, count));
        });
        ui.at(28.0, 92.0, |ui| {
            let launch = Style::new()
                .fill(NIGHT)
                .text(WHITE)
                .radius(18.0)
                .hovered(|s| s.scale(1.05))
                .pressed(|s| s.scale(0.95));
            if ui.button("Launch").style(launch).width(120.0).clicked() {
                *launches += 1;
            }
        });
    })
    .width(WIDTH)
    .height(HEIGHT)
    .style(Style::new().turn(TILT));
}

fn draw(paint: &mut Painter, ticket: &State, count: u32) {
    let area = ticket.area;
    let tear = area.y + TEAR;
    let (left, right) = (area.x + ROUND, area.right() - ROUND);
    let (top, bottom) = (area.y + ROUND, area.bottom() - ROUND);
    let paper = Path::arc((left, top), ROUND, 180.0, 270.0)
        .arc_around((right, top), ROUND, 270.0, 360.0)
        .arc_around((area.right(), tear), NOTCH, 270.0, 90.0)
        .arc_around((right, bottom), ROUND, 0.0, 90.0)
        .arc_around((left, bottom), ROUND, 90.0, 180.0)
        .arc_around((area.x, tear), NOTCH, 90.0, -90.0)
        .close();
    paint.fill(
        &paper,
        Fill::straight(60.0, [(0.0, SUN), (0.5, rgb(0xff7a6b)), (1.0, ROSE)]),
    );
    let line = Path::new()
        .move_to((area.x + NOTCH + 8.0, tear))
        .line_to((area.right() - NOTCH - 8.0, tear));
    paint.stroke(&line, Stroke::new(2.0).dashed(0.0, 7.0), NIGHT.alpha(0.6));
    let stub = Area::new(area.x, area.y + 8.0, area.width, TEAR - 16.0);
    paint.lettered(34.0, 700.0, |paint| {
        paint.text(stub.down(-8.0), &format!("{count:03}"), NIGHT);
    });
    paint.lettered(11.0, 600.0, |paint| {
        paint.text(stub.down(20.0), "LAUNCHES", NIGHT.alpha(0.7));
    });
}
