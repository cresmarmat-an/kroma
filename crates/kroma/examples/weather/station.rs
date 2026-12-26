//! The window: the paper on the left, and the drum and the keys on the right.

use kroma::{Align, Length, Painter, Role, State, Ui};

use crate::drum::{self, Drum};
use crate::ink::{self, BOLD, PAPER, PLAIN, RED, TYPED};
use crate::paper;
use crate::record::{DAY, Date, HOURS, Most, Reading, Record};

const GAP: f32 = 26.0;
const WEEK: usize = 7 * DAY;

pub struct Station {
    record: Record,
    /// The keys that go to a record, with its hour.
    records: [(&'static str, usize); 5],
    drum: Drum,
    picked: usize,
    /// The line that the paper still has to bring into view.
    goal: Option<usize>,
    date: String,
    /// What is wrong with the date that was typed.
    trouble: Option<&'static str>,
}

impl Station {
    pub fn new() -> Self {
        let record = Record::new();
        let records = Most::ALL.map(|(most, name)| (name, record.hour_of(most)));
        let picked = record.hour_of(Most::Low);
        Self {
            record,
            records,
            drum: Drum::new(picked),
            picked,
            goal: Some(picked),
            date: String::new(),
            trouble: None,
        }
    }

    fn pick(&mut self, hour: usize) {
        self.picked = hour.min(HOURS - 1);
        self.drum.turn_to(self.picked);
    }

    fn go_to(&mut self, hour: usize) {
        self.pick(hour);
        self.goal = Some(self.picked);
    }

    pub fn show(&mut self, ui: &mut Ui) {
        self.listen(ui);
        ui.row(|ui| {
            let goal = self.goal.take();
            if let Some(hour) = paper::show(ui, &self.record, self.picked, goal) {
                self.pick(hour);
            }
            ui.column(|ui| self.instruments(ui))
                .gap(0.0)
                .width(drum::WIDTH)
                .height(Length::Fill(1.0));
        })
        .gap(GAP)
        .style(kroma::Style::new().padding(GAP, 0.0))
        .width(Length::Fill(1.0))
        .height(Length::Fill(1.0));
    }

    fn listen(&mut self, ui: &mut Ui) {
        let steps = [
            ("PageUp", self.picked.saturating_sub(DAY)),
            ("PageDown", self.picked + DAY),
        ];
        for (keys, hour) in steps {
            if ui.shortcut(keys) {
                self.go_to(hour);
            }
        }
    }

    fn instruments(&mut self, ui: &mut Ui) {
        let space = |ui: &mut Ui, height: f32| {
            ui.row(|_| {}).height(height);
        };
        space(ui, 30.0);
        if let Some(hour) = self.drum.show(ui, &self.record) {
            self.picked = hour;
            self.goal = Some(hour);
        }
        space(ui, 24.0);
        let (hour, reading) = (self.picked, *self.record.at(self.picked));
        ui.custom(Role::Text, spoken(hour, &reading))
            .size(Length::Fill(1.0), 148.0)
            .draw(move |paint: &mut Painter, slip: &State| card(paint, slip, hour, &reading));
        space(ui, 20.0);
        self.jumps(ui);
        space(ui, 16.0);
        self.dates(ui);
    }

    fn jumps(&mut self, ui: &mut Ui) {
        let mut go = None;
        let mut key = |ui: &mut Ui, label: &str, hour: Option<usize>| {
            let key = ui.button(label).look(ink::key).width(Length::Fill(1.0));
            if key.height(40.0).disabled(hour.is_none()).clicked() {
                go = hour;
            }
        };
        let most = self.records.map(|(name, hour)| (name, Some(hour)));
        let later = self.picked + WEEK;
        let last = [
            ("Week back", self.picked.checked_sub(WEEK)),
            ("Week on", (later < HOURS).then_some(later)),
        ];
        let (top, bottom) = most.split_at(3);
        ui.column(|ui| {
            for keys in [top, bottom, &last] {
                ui.row(|ui| {
                    for &(label, hour) in keys {
                        key(ui, label, hour);
                    }
                })
                .gap(8.0)
                .width(Length::Fill(1.0));
            }
        })
        .gap(8.0)
        .width(Length::Fill(1.0));
        if let Some(hour) = go {
            self.go_to(hour);
        }
    }

    fn dates(&mut self, ui: &mut Ui) {
        ui.row(|ui| {
            let sent = ui
                .text_field("Go to a day", &mut self.date)
                .hint("2019-02-14")
                .width(Length::Fill(1.0))
                .height(40.0)
                .submitted();
            let pressed = ui.button("Find").look(ink::key).width(90.0).height(40.0);
            if pressed.clicked() || sent {
                self.trouble = None;
                match Date::find(&self.date) {
                    Some(hour) => self.go_to(hour),
                    None => self.trouble = Some("The log runs from 2015-01-01 to 2026-05-29."),
                }
            }
        })
        .gap(8.0)
        .align(Align::End)
        .width(Length::Fill(1.0));
        if let Some(trouble) = self.trouble {
            ui.row(|_| {}).height(6.0);
            ui.text(trouble)
                .style(kroma::Style::new().text(RED).font_size(14.0));
        }
    }
}

fn spoken(hour: usize, reading: &Reading) -> String {
    format!(
        "{}, {:02}:00. {:.1} degrees, {}, wind {:.0} knots, {:.0} hectopascals",
        Date::of(hour),
        hour % DAY,
        reading.warmth,
        reading.sky.name(),
        reading.wind,
        reading.pressure
    )
}

/// The picked hour, typed on an index card.
fn card(paint: &mut Painter, slip: &State, hour: usize, reading: &Reading) {
    let area = slip.area;
    paint.rect(area, PAPER);
    let line = kroma::Area::new(area.x, area.y + 38.0, area.width, 1.5);
    paint.rect(line, RED.alpha(0.55));
    let left = area.x + 18.0;
    paint.lettered(15.0, BOLD, |paint| {
        let words = format!("{}  {:02}:00", Date::of(hour), hour % DAY);
        ink::typed(paint, (left, area.y + 21.0), &words, TYPED);
    });
    paint.lettered(46.0, PLAIN, |paint| {
        let words = format!("{:.1}\u{b0}", reading.warmth);
        ink::typed(
            paint,
            (left, area.y + 86.0),
            &words,
            ink::ribbon(reading.warmth),
        );
    });
    ink::typed(paint, (left, area.y + 124.0), reading.sky.name(), TYPED);
    let facts = [
        format!("wind   {:.0} kn {}", reading.wind, reading.from),
        format!("air    {:.1} hPa", reading.pressure),
        format!("damp   {:.0} %", reading.damp),
        format!("rain   {:.1} mm", reading.rain),
    ];
    for (row, words) in facts.iter().enumerate() {
        let at = (area.x + 180.0, area.y + 60.0 + 22.0 * row as f32);
        ink::typed(paint, at, words, TYPED);
    }
}
