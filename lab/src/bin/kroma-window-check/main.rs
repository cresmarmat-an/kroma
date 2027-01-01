/*!
    Checks on a real computer what windows can do there: show what is behind them, stay in front,
    follow the mouse, and let clicks through. It asks one thing at a time, and ends with a few lines
    of text to copy.
*/

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod film;
mod log;
mod questions;
mod ring;

use std::process::ExitCode;

use kroma::{Color, Length, Style, Theme, Ui, rgb};

use film::Film;
use log::Log;
use questions::{Answer, STEPS, Step, StepKind};
use ring::Ring;

const PAPER: Color = rgb(0xf4f5f1);
const INK: Color = rgb(0x1f2a30);
const BLUE: Color = rgb(0x1f5f8b);
const GREEN: Color = rgb(0x2f7d4f);
const RED: Color = rgb(0xb23a2e);

struct Check {
    step: usize,
    answers: Vec<Vec<Answer>>,
    ring: Ring,
    film: Film,
    /// What each screen is like.
    screens: Vec<String>,
    copied: bool,
    log: Log,
}

fn main() -> ExitCode {
    // The program runs itself once more, so that it can keep what Kroma says about the computer.
    let Some(log) = Log::of_this_run() else {
        return log::run_with_log();
    };
    match show(log) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("the check stopped: {error}");
            ExitCode::FAILURE
        }
    }
}

fn show(log: Log) -> kroma::Result {
    let mut check = Check {
        step: 0,
        answers: STEPS
            .iter()
            .map(|step| vec![Answer::Open; step.questions.len()])
            .collect(),
        ring: Ring::default(),
        film: Film::default(),
        screens: Vec::new(),
        copied: false,
        log,
    };
    kroma::app("Kroma window check")
        .size(600.0, 560.0)
        .theme(theme())
        .window(|window| window.position(80.0, 40.0).resizable(false))
        .run(move |ui| {
            check.note_screens(ui);
            match check.steps().get(check.step) {
                Some(step) => check.ask(ui, step),
                None => check.tell(ui),
            }
            let uses_ring = |step: &Step| matches!(step.kind, StepKind::Ring | StepKind::Hole);
            check
                .ring
                .show(ui, check.steps().get(check.step).is_some_and(uses_ring));
            check.film.show(ui);
        })
}

fn theme() -> Theme {
    let mut theme = Theme::light()
        .accent(BLUE)
        .radius(6.0)
        .control("window", Style::new().padding(32.0, 28.0));
    theme.background = PAPER;
    theme.text = INK;
    theme.spacing = 9.0;
    theme
}

impl Check {
    /// What there is to check on this computer.
    fn steps(&self) -> &'static [Step] {
        let only_one = self.screens.len() < 2;
        &STEPS[..STEPS.len() - usize::from(only_one)]
    }

    fn note_screens(&mut self, ui: &mut Ui) {
        let screens = ui.screens();
        let sizes = screens.iter().map(|screen| {
            let (size, scale) = (screen.size, screen.scale);
            let pixels = |length: f32| (length * scale).round();
            format!(
                "{} x {} at {scale}",
                pixels(size.width),
                pixels(size.height)
            )
        });
        self.screens = sizes.collect();
    }

    fn ask(&mut self, ui: &mut Ui, step: &Step) {
        ui.quiet_text(format!("Step {} of {}", self.step + 1, self.steps().len()));
        ui.heading(step.title);
        ui.text(step.task).width(Length::Fill(1.0));
        let found = match step.kind {
            StepKind::Ring => {
                ring::stripes(ui);
                None
            }
            StepKind::Hole => ring::target(ui),
            StepKind::Clicks => self.film.clicks_through(ui),
            StepKind::Speed => self.film.speed(ui),
        };
        let answers = &mut self.answers[self.step];
        if let (Some(found), Some(first)) = (found, answers.first_mut()) {
            *first = found;
        }
        for (index, (question, answer)) in step.questions.iter().zip(answers.iter_mut()).enumerate()
        {
            questions::ask(ui.key(index), question, answer);
        }
        ui.spacer();
        let is_answered = self.answers[self.step]
            .iter()
            .all(|answer| *answer != Answer::Open);
        let (mut back, mut on) = (false, false);
        ui.row(|ui| {
            back = ui.button("Back").disabled(self.step == 0).clicked();
            on = ui.main_button("Next").disabled(!is_answered).clicked();
        });
        if back {
            self.step -= 1;
        }
        if on {
            self.step += 1;
        }
        if back || on {
            self.film.stop();
        }
    }

    /// The last page: what came out, to read and to copy.
    fn tell(&mut self, ui: &mut Ui) {
        ui.heading("That's all, thank you");
        ui.text("Press the button, and paste the text into the chat.");
        let report = self.report();
        ui.row(|ui| {
            if ui.button("Back").clicked() {
                self.step -= 1;
            }
            let label = if self.copied {
                "Copied"
            } else {
                "Copy the text"
            };
            if ui.main_button(label).clicked() {
                ui.copy(report.clone());
                self.copied = true;
            }
        });
        ui.scroll(|ui| {
            for (index, line) in report.lines().enumerate() {
                let color = match line.rsplit_once(": ") {
                    Some((_, "yes")) => GREEN,
                    Some((_, "no")) => RED,
                    _ => INK,
                };
                ui.key(index).text(line).style(Style::new().text(color));
            }
        })
        .gap(4.0);
    }

    fn report(&self) -> String {
        let mut lines = vec![
            format!("Kroma window check {}", env!("CARGO_PKG_VERSION")),
            format!("Screens: {}", self.screens.join(", ")),
        ];
        lines.extend(self.log.about_drawing());
        lines.push(format!(
            "Kroma says see-through works: {}",
            self.ring.verdict()
        ));
        for (step, answers) in self.steps().iter().zip(&self.answers) {
            for (question, answer) in step.questions.iter().zip(answers) {
                lines.push(format!("{}: {answer}", question.short));
            }
        }
        lines.join("\n")
    }
}
