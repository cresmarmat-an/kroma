//! The long sheet of paper. Only the lines that show are ever made.

use kroma::{Area, Length, Painter, Point, State, Ui};

use crate::ink::{self, BAR, BOLD, MARKER, PAPER, PLAIN, RULE, TYPED};
use crate::record::{DAY, Date, HOURS, Reading, Record};

pub const WIDTH: f32 = 706.0;
const LINE: f32 = 23.0;
/// The part of each edge that the printer pulls the paper by.
const EDGE: f32 = 32.0;
const TITLE_HEIGHT: f32 = 64.0;
/// Lines of one color before the next begins.
const BAR_LINES: usize = 3;
/// How many letters the columns stand from the left.
const TITLES: [(usize, &str); 9] = [
    (0, "DAY"),
    (12, "HOUR"),
    (20, "TEMP C"),
    (28, "HUMID"),
    (36, "PRESS"),
    (44, "WIND"),
    (50, "FROM"),
    (56, "RAIN"),
    (63, "SKY"),
];

/// Shows the paper. `goal` is a line to bring into view. Tells which line was picked.
pub fn show(ui: &mut Ui, record: &Record, picked: usize, goal: Option<usize>) -> Option<usize> {
    let mut chosen = None;
    ui.column(|ui| {
        ui.custom(kroma::Role::Text, "Columns")
            .size(Length::Fill(1.0), TITLE_HEIGHT)
            .draw(titles);
        let lines = ui
            .list(HOURS, LINE, |ui, hour| {
                let reading = *record.at(hour);
                let line = ui
                    .button(spoken(hour, &reading))
                    .look(move |paint: &mut Painter, line: &State| {
                        print(paint, line, hour, &reading, hour == picked);
                    })
                    .width(Length::Fill(1.0))
                    .height(LINE);
                if line.clicked() {
                    chosen = Some(hour);
                }
            })
            .padding(0.0)
            .bar(|paint: &mut Painter, bar: &State| {
                let shown = 0.45 + 0.35 * bar.hover_amount.max(bar.press_amount);
                paint.rounded(bar.area, 1.0, TYPED.alpha(shown));
            });
        if let Some(goal) = goal {
            const AROUND: f32 = 7.0;
            let top = goal as f32 * LINE;
            lines.show((top - AROUND * LINE).max(0.0)..top + (AROUND + 1.0) * LINE);
        }
    })
    .gap(0.0)
    .width(WIDTH)
    .height(Length::Fill(1.0));
    chosen
}

/// What a screen reader says for a line.
fn spoken(hour: usize, reading: &Reading) -> String {
    format!(
        "{}, {:02}:00, {:.1} degrees, {}",
        Date::of(hour),
        hour % DAY,
        reading.warmth,
        reading.sky.name(),
    )
}

fn sheet(paint: &mut Painter, area: Area) {
    paint.rect(area, PAPER);
    for x in [area.x + EDGE, area.right() - EDGE] {
        let fold = Area::new(x, area.y, paint.pixel(), area.height);
        paint.rect(fold, RULE);
    }
}

fn holes(paint: &mut Painter, area: Area) {
    for x in [area.x + EDGE / 2.0, area.right() - EDGE / 2.0] {
        ink::hole(paint, Point::new(x, area.center().y));
    }
}

fn titles(paint: &mut Painter, state: &State) {
    let area = state.area;
    sheet(paint, area);
    holes(
        paint,
        Area {
            height: LINE,
            ..area
        }
        .down(area.height - LINE),
    );
    holes(
        paint,
        Area {
            height: LINE,
            ..area
        }
        .down(area.height - 2.0 * LINE),
    );
    let left = area.x + EDGE + 10.0;
    paint.lettered(15.0, BOLD, |paint| {
        let letter = paint.text_size("0").width;
        for (column, title) in TITLES {
            let at = (left + letter * column as f32, area.bottom() - 15.0);
            ink::typed(paint, at, title, TYPED);
        }
    });
    paint.lettered(13.0, PLAIN, |paint| {
        let words = "HOLLIN FELL   STATION 0417   512 M ABOVE THE SEA   ONE LINE AN HOUR";
        ink::typed(paint, (left, area.y + 17.0), words, TYPED);
    });
    let line = Area::new(
        area.x + EDGE,
        area.bottom() - 1.0,
        area.width - 2.0 * EDGE,
        1.0,
    );
    paint.rect(line, RULE);
}

fn print(paint: &mut Painter, line: &State, hour: usize, reading: &Reading, picked: bool) {
    let area = line.area;
    sheet(paint, area);
    holes(paint, area);
    let print = Area::new(area.x + EDGE, area.y, area.width - 2.0 * EDGE, area.height);
    if hour / BAR_LINES % 2 == 1 {
        paint.rect(print, BAR);
    }
    if picked {
        paint.rounded(print.grow(-2.0), 3.0, MARKER);
    } else if line.hover_amount > 0.0 {
        paint.rounded(print.grow(-2.0), 3.0, MARKER.alpha(0.4 * line.hover_amount));
    }
    if line.focused {
        paint.outline(print.shrink(1.0), 3.0, 1.5, line.theme.accent);
    }
    let (left, middle) = (print.x + 10.0, area.center().y);
    paint.lettered(15.0, PLAIN, |paint| {
        type_reading(paint, (left, middle), hour, reading);
    });
    if hour.is_multiple_of(DAY) {
        let date = Date::of(hour);
        let words = format!("{} {} {}", date.weekday(), date.day, date.month());
        paint.lettered(15.0, BOLD, |paint| {
            ink::typed(paint, (left, middle), &words, TYPED);
        });
    }
}

fn type_reading(paint: &mut Painter, (left, y): (f32, f32), hour: usize, reading: &Reading) {
    let letter = paint.text_size("0").width;
    let mut cell = |column: usize, words: &str, color| {
        let at = (left + letter * column as f32, y);
        ink::typed(paint, at, words, color);
    };
    let rain = match reading.rain {
        rain if rain < 0.05 => "   .".to_owned(),
        rain => format!("{rain:4.1}"),
    };
    cell(12, &format!("{:02}:00", hour % DAY), TYPED);
    cell(
        20,
        &format!("{:5.1}", reading.warmth),
        ink::ribbon(reading.warmth),
    );
    cell(28, &format!("{:4.0}", reading.damp), TYPED);
    cell(36, &format!("{:6.1}", reading.pressure), TYPED);
    cell(44, &format!("{:3.0}", reading.wind), TYPED);
    cell(51, reading.from, TYPED);
    cell(56, &rain, TYPED);
    cell(63, reading.sky.name(), TYPED);
}
