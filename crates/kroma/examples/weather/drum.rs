//! The barograph: a drum with a week of chart paper, and a pen that rises with the air pressure.

use kroma::{Area, Color, Fill, Painter, Path, Point, Role, State, Stroke, Ui, rgb};

use crate::ink;
use crate::record::{DAY, Date, HOURS, Record};

pub const WIDTH: f32 = 372.0;
const HEIGHT: f32 = 262.0;
/// The brass at the top and the bottom of the drum.
const RIM: f32 = 11.0;
const HOUR_WIDTH: f32 = 2.4;
/// How long the arm of the pen is. It swings, so the hours on the paper are bent as well.
const ARM: f32 = 250.0;
/// Where the pen stands when it is level, as a part of the width.
const PEN: f32 = 0.72;
const LOWEST: f32 = 955.0;
const HIGHEST: f32 = 1050.0;
/// How long the drum takes to get most of the way to another hour.
const TURNING: f32 = 0.09;
/// Nobody sees the last part of an hour. After years of hours, the numbers can't get much closer.
const CLOSE: f32 = 0.1;

const CHART: Color = rgb(0xfaf1dc);
const CHART_LINE: Color = rgb(0xcf7d58);
const TRACE: Color = rgb(0x3d2f8c);
const BRASS: Color = rgb(0xb58f45);
const STEEL: Color = rgb(0x4b4f52);

pub struct Drum {
    /// The hour under the pen now, and the one that the drum turns to.
    now: f32,
    goal: f32,
}

impl Drum {
    pub fn new(hour: usize) -> Self {
        let now = hour as f32;
        Self { now, goal: now }
    }

    pub fn turn_to(&mut self, hour: usize) {
        self.goal = hour as f32;
        // Years of paper would only flash by, so it starts a week away.
        let week = (7 * DAY) as f32;
        self.now = self.now.clamp(self.goal - week, self.goal + week);
    }

    /// Shows the drum. Tells which hour it was turned to by hand.
    pub fn show(&mut self, ui: &mut Ui, record: &Record) -> Option<usize> {
        if (self.goal - self.now).abs() < CLOSE || ui.wants_calm() {
            self.now = self.goal;
        } else {
            let part = 1.0 - (-ui.animate() / TURNING).exp();
            self.now += (self.goal - self.now) * part;
        }
        let words = format!(
            "Drum, {:.0} hectopascals",
            record.at(self.goal as usize).pressure
        );
        let drum = ui.custom(Role::Slider, words).size(WIDTH, HEIGHT).movable();
        let turned = drum.moved().x / HOUR_WIDTH;
        if turned != 0.0 {
            self.goal = (self.goal - turned).clamp(0.0, (HOURS - 1) as f32);
            self.now = self.goal;
        }
        let (now, record) = (self.now, record.clone());
        drum.draw(move |paint: &mut Painter, state: &State| draw(paint, state, now, &record))
            .cursor(kroma::Cursor::Grab);
        (turned != 0.0).then_some(self.goal.round() as usize)
    }
}

/// The part of the drum that has paper on it, and what stands where.
struct Chart {
    paper: Area,
    now: f32,
}

impl Chart {
    fn height_of(&self, pressure: f32) -> f32 {
        let part = (pressure - LOWEST) / (HIGHEST - LOWEST);
        self.paper.bottom() - part * self.paper.height
    }

    /// How far the pen moves to the right when it leaves the middle.
    fn lean(&self, y: f32) -> f32 {
        let rise = y - self.paper.center().y;
        ARM - (ARM * ARM - rise * rise).sqrt()
    }

    fn place(&self, hour: f32, y: f32) -> Point {
        let pen = self.paper.x + self.paper.width * PEN;
        Point::new(pen + (hour - self.now) * HOUR_WIDTH + self.lean(y), y)
    }

    fn hour_line(&self, hour: f32) -> Path {
        const STEPS: usize = 12;
        let points: Vec<Point> = (0..=STEPS)
            .map(|step| self.paper.y + self.paper.height * step as f32 / STEPS as f32)
            .map(|y| self.place(hour, y))
            .collect();
        Path::smooth(&points)
    }

    /// The first and the last hour that can show.
    fn hours(&self) -> (usize, usize) {
        let before = self.paper.width * PEN / HOUR_WIDTH + 20.0;
        let after = self.paper.width * (1.0 - PEN) / HOUR_WIDTH + 1.0;
        let first = (self.now - before).max(0.0) as usize;
        (first, ((self.now + after) as usize).min(HOURS - 1))
    }
}

fn draw(paint: &mut Painter, state: &State, now: f32, record: &Record) {
    let area = state.area;
    let paper = Area {
        height: area.height - 2.0 * RIM,
        ..area
    }
    .down(RIM);
    let chart = Chart { paper, now };
    paint.clipped(paper, 0.0, |paint| {
        paint.rect(paper, CHART);
        rule(paint, &chart);
        trace(paint, &chart, record);
        // The drum is round, so its sides turn away from the light.
        let shade = |dark: f32| rgb(0x4a3520).alpha(dark);
        let sides = [(0.0, 0.42), (0.16, 0.0), (0.84, 0.0), (1.0, 0.42)];
        let round = Fill::straight(0.0, sides.map(|(at, dark)| (at, shade(dark))));
        paint.rounded(paper, 0.0, round);
        pen(paint, &chart, record);
    });
    for y in [area.y, area.bottom() - RIM] {
        let rim = Area::new(area.x - 5.0, y, area.width + 10.0, RIM);
        paint.rounded(rim, 2.0, BRASS);
        paint.rect(
            Area::new(rim.x + 2.0, rim.y + 2.0, rim.width - 4.0, 2.0),
            rgb(0xe2c480),
        );
    }
    if state.focused {
        paint.outline(area.grow(8.0), 3.0, 2.0, state.theme.accent);
    }
}

/// The printed lines: every five hectopascals, every six hours, and the names of the days.
fn rule(paint: &mut Painter, chart: &Chart) {
    let paper = chart.paper;
    for step in 0..=((HIGHEST - LOWEST) / 5.0) as usize {
        let pressure = LOWEST + step as f32 * 5.0;
        let strong = pressure % 10.0 == 0.0;
        let y = chart.height_of(pressure);
        let line = Area::new(paper.x, y - 0.5, paper.width, 1.0);
        paint.rect(line, CHART_LINE.alpha(if strong { 0.75 } else { 0.32 }));
    }
    let (first, last) = chart.hours();
    for hour in (first..=last + DAY).filter(|hour| hour.is_multiple_of(6)) {
        let midnight = hour.is_multiple_of(DAY);
        let color = CHART_LINE.alpha(if midnight { 0.9 } else { 0.32 });
        paint.stroke(&chart.hour_line(hour as f32), 1.0, color);
    }
    paint.lettered(12.0, ink::BOLD, |paint| {
        for midnight in (first / DAY * DAY..=last).step_by(DAY) {
            let noon = chart.place((midnight + DAY / 2) as f32, paper.y + 13.0);
            let date = Date::of(midnight);
            let words = format!("{} {}", date.weekday(), date.day);
            let room = paint.text_size(&words);
            let plate = Area::new(
                noon.x - room.width / 2.0 - 2.0,
                noon.y - 7.0,
                room.width + 4.0,
                14.0,
            );
            paint.rect(plate, CHART);
            ink::typed(paint, (plate.x + 2.0, noon.y), &words, CHART_LINE);
        }
        for pressure in [960.0, 980.0, 1000.0, 1020.0, 1040.0] {
            for midnight in (first.next_multiple_of(DAY)..=last).step_by(2 * DAY) {
                let words = format!("{pressure:.0}");
                let room = paint.text_size(&words);
                let at = chart.place(midnight as f32, chart.height_of(pressure));
                let plate = Area::new(
                    at.x - room.width / 2.0 - 1.0,
                    at.y - 7.0,
                    room.width + 2.0,
                    14.0,
                );
                paint.rect(plate, CHART);
                ink::typed(paint, (plate.x + 1.0, at.y), &words, CHART_LINE);
            }
        }
    });
}

/// The ink that the pen left behind, up to where it stands.
fn trace(paint: &mut Painter, chart: &Chart, record: &Record) {
    let (first, _) = chart.hours();
    let whole = chart.now as usize;
    let mut line = Path::new();
    for hour in first..=whole {
        let y = chart.height_of(record.at(hour).pressure);
        let point = chart.place(hour as f32, y);
        line = if line.is_empty() {
            line.move_to(point)
        } else {
            line.line_to(point)
        };
    }
    paint.stroke(&line.line_to(tip(chart, record)), Stroke::new(1.8), TRACE);
}

fn tip(chart: &Chart, record: &Record) -> Point {
    let (hour, part) = (chart.now as usize, chart.now.fract());
    let (from, to) = (record.at(hour).pressure, record.at(hour + 1).pressure);
    chart.place(chart.now, chart.height_of(from + (to - from) * part))
}

fn pen(paint: &mut Painter, chart: &Chart, record: &Record) {
    let tip = tip(chart, record);
    let pivot = Point::new(
        chart.paper.x + chart.paper.width * PEN + ARM,
        chart.paper.center().y,
    );
    let along = |part: f32| {
        Point::new(
            tip.x + (pivot.x - tip.x) * part,
            tip.y + (pivot.y - tip.y) * part,
        )
    };
    let shadow = |point: Point| Point::new(point.x + 3.0, point.y + 5.0);
    paint.line(
        shadow(along(0.03)),
        shadow(pivot),
        3.0,
        rgb(0x4a3520).alpha(0.22),
    );
    paint.line(along(0.05), pivot, 3.0, STEEL);
    let nib = Path::new()
        .move_to(tip)
        .line_to((along(0.07).x, along(0.07).y - 4.5))
        .line_to((along(0.07).x, along(0.07).y + 4.5))
        .close();
    paint.fill(&nib, STEEL);
}
