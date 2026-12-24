//! A chart with a smooth line, a fading area under it and a dashed limit.

use kroma::{Fill, Painter, Path, Point, Role, State, Stroke, Ui};

use crate::{MINT, ROSE, VIOLET, WHITE};

const WIDTH: f32 = 424.0;
const HEIGHT: f32 = 214.0;
const READINGS: [f32; 11] = [
    0.22, 0.34, 0.28, 0.52, 0.46, 0.7, 0.55, 0.62, 0.86, 0.74, 0.92,
];

pub fn chart(ui: &mut Ui, power: f32) {
    let readings: Vec<String> = READINGS
        .iter()
        .map(|reading| format!("{:.0}", reading * power * 100.0))
        .collect();
    ui.custom(Role::Image, format!("Output: {}", readings.join(", ")))
        .size(WIDTH, HEIGHT)
        .draw(move |paint: &mut Painter, chart: &State| draw(paint, chart, power));
}

fn draw(paint: &mut Painter, chart: &State, power: f32) {
    let area = chart.area.shrink(14.0);
    let step = area.width / (READINGS.len() - 1) as f32;
    let points: Vec<Point> = READINGS
        .iter()
        .enumerate()
        .map(|(index, reading)| {
            let height = area.height * reading * power;
            Point::new(area.x + step * index as f32, area.bottom() - height)
        })
        .collect();
    let line = Path::smooth(&points);
    let under = line
        .clone()
        .line_to((area.right(), area.bottom()))
        .line_to((area.x, area.bottom()))
        .close();
    let fade = Fill::straight(
        90.0,
        [
            (0.0, VIOLET.alpha(0.55)),
            (0.6, VIOLET.alpha(0.18)),
            (1.0, VIOLET.alpha(0.0)),
        ],
    );
    let limit = area.y + area.height * 0.3;
    let dashes = Path::new()
        .move_to((area.x, limit))
        .line_to((area.right(), limit));
    paint.fill(&under, fade.over(area));
    paint.stroke(&dashes, Stroke::new(1.5).dashed(6.0, 6.0), ROSE.alpha(0.7));
    paint.stroke(&line, 3.5, Fill::gradient(VIOLET, MINT, 0.0));
    if let Some(last) = points.last() {
        paint.circle(*last, 9.0, MINT.alpha(0.25));
        paint.circle(*last, 4.5, WHITE);
    }
}
