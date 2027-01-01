//! What the check asks for, in the words that somebody who never saw Kroma can follow.

use std::fmt;

use kroma::{Length, Ui};

#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    Open,
    Yes,
    No,
    /// Something that was measured.
    Found(String),
}

impl fmt::Display for Answer {
    fn fmt(&self, to: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Open => to.write_str("not answered"),
            Self::Yes => to.write_str("yes"),
            Self::No => to.write_str("no"),
            Self::Found(words) => to.write_str(words),
        }
    }
}

pub struct Question {
    /// What the program asks.
    pub words: &'static str,
    /// What the text at the end calls it.
    pub short: &'static str,
    /// Whether the program finds the answer out by itself.
    pub is_measured: bool,
}

impl Question {
    const fn new(words: &'static str, short: &'static str) -> Self {
        Self {
            words,
            short,
            is_measured: false,
        }
    }
}

/// What a step shows between its task and its questions.
pub enum StepKind {
    /// Stripes to lay the ring on.
    Ring,
    /// A button to click through the hole.
    Hole,
    /// A button under a film.
    Clicks,
    /// Something that moves over the whole screen.
    Speed,
}

pub struct Step {
    pub title: &'static str,
    pub task: &'static str,
    pub kind: StepKind,
    pub questions: &'static [Question],
}

/// The last one is only for computers with more than one screen.
pub const STEPS: [Step; 6] = [
    Step {
        title: "A ring of blue glass",
        task: "There is a round ring of glass on your screen. Drag it by its blue part until it \
               lies on these stripes.",
        kind: StepKind::Ring,
        questions: &[
            Question::new("Do you see the stripes through the glass?", "See-through"),
            Question::new(
                "Did the ring follow the mouse without falling behind?",
                "Dragged by its content",
            ),
            Question::new(
                "Is there only a soft round shadow, and no box around the ring?",
                "Shadow follows the form",
            ),
        ],
    },
    Step {
        title: "It stays in front",
        task: "Click on this window, beside the ring. Open another program too if you like, and \
               drag the ring over it. Then look at the bar with your open programs.",
        kind: StepKind::Ring,
        questions: &[
            Question::new(
                "Does the ring stay in front of everything you click on?",
                "Stays on top",
            ),
            Question::new(
                "Does the bar show only one window for this check, and none for the ring?",
                "Not in the taskbar",
            ),
        ],
    },
    Step {
        title: "Click through the hole",
        task: "Drag the ring until its hole lies on this button. Then click the button through \
               the hole.",
        kind: StepKind::Hole,
        questions: &[Question::new(
            "Did the button count your click?",
            "Click through the hole",
        )],
    },
    Step {
        title: "Click through a film",
        task: "Lay the film on. It makes the whole screen yellow until you have clicked three \
               times, or for twenty seconds. While it is there, click \"Count\" three times.",
        kind: StepKind::Clicks,
        questions: &[Question::new(
            "Did the button count while the screen was yellow?",
            "Clicks through a layer",
        )],
    },
    Step {
        title: "How fast it is",
        task: "Start it, and keep your hands off the mouse. A bar moves over the whole screen for \
               five seconds, and everything else shows through.",
        kind: StepKind::Speed,
        questions: &[
            Question {
                words: "Pictures a second",
                short: "Pictures a second over the whole screen",
                is_measured: true,
            },
            Question::new("Did the bar move smoothly?", "Moves smoothly"),
        ],
    },
    Step {
        title: "Another screen",
        task: "Drag the ring over to your other screen and let go of it there.",
        kind: StepKind::Ring,
        questions: &[
            Question::new(
                "Is the ring as large there as it was here?",
                "Same size on another screen",
            ),
            Question::new("Is its edge as sharp there?", "As sharp on another screen"),
        ],
    },
];

/// Shows a question with its two answers. What was measured needs no answer.
pub fn ask(ui: &mut Ui, question: &Question, answer: &mut Answer) {
    if question.is_measured {
        let found = match answer {
            Answer::Open => "press Start to find out".to_owned(),
            answer => answer.to_string(),
        };
        ui.text(format!("{}: {found}", question.words));
        return;
    }
    ui.column(|ui| {
        ui.text(question.words).width(Length::Fill(1.0));
        ui.radio_group(|ui| {
            ui.row(|ui| {
                ui.radio("Yes", answer, Answer::Yes);
                ui.radio("No", answer, Answer::No);
            })
            .gap(20.0);
        });
    })
    .gap(5.0)
    .width(Length::Fill(1.0));
}
