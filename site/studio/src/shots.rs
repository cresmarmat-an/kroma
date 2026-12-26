//! Which pictures are taken of which program, and what happens in the window before each.

use std::time::Duration;

use real_kroma::{Area, Size};

/// Something a user does.
pub enum Act {
    Click(&'static str),
    /// Clicks with the right mouse button.
    RightClick(&'static str),
    Hover(&'static str),
    Drag(&'static str, f32, f32),
    Scroll(&'static str, f32, f32),
    /// Clicks a place, for controls that aren't boxes.
    ClickAt(f32, f32),
    /// Holds a control down, until [`Act::Release`].
    Press(&'static str),
    Release,
    Type(&'static str),
    /// Tries to close the window.
    Close,
    /// Lets time pass, for programs that move by themselves.
    Wait(Duration),
    /// Moves the mouse out of the window.
    Leave,
}

/// One picture. What happened before earlier pictures of the program has still happened.
pub struct Shot {
    pub name: String,
    pub acts: Vec<Act>,
    /// Another size than the program asks for.
    pub size: Option<Size>,
    /// Whether the page has to know where the buttons are.
    pub finds_buttons: bool,
    /// Without the window's own color, so that it lies on whatever the page has there.
    pub is_bare: bool,
    /// Saved as JPEG, because photos make huge PNG files.
    pub has_photos: bool,
    /// The only part of the window that is in the picture.
    pub part: Option<Area>,
}

/// How far the counter on the home page counts.
const MOST_CLICKS: usize = 9;
/// Where the jellyfish in front is in the window of the dive planner.
const JELLY: Area = Area::new(430.0, 72.0, 460.0, 520.0);
/// Where the buttons of the timer are in its window.
const BUTTONS: Area = Area::new(70.0, 182.0, 220.0, 88.0);
/// By then a menu is open, and nothing moves any more.
const OPEN: Duration = Duration::from_millis(600);
/// By then the words beside a control show.
const TOLD: Duration = Duration::from_secs(2);
/// What somebody wrote into the notes.
const NOTE: &str = "Ask Ana for the key\nBread, milk, coffee\nTrain on Friday at 7:15, platform 4";
/// By then the dive planner has come in, and water moves.
const SETTLED: Duration = Duration::from_secs(2);

/// The pictures of a program. One that isn't named here gets a single picture of its start.
pub fn of(program: &str) -> Vec<Shot> {
    match program {
        "counter" => counter(),
        "timer_2" => vec![shot(program, vec![Act::Click("Start"), Act::Leave])],
        "timer_3" => vec![shot(
            program,
            vec![Act::Drag("Minutes", 28.0, 0.0), Act::Leave],
        )],
        "style_1" => vec![shot(
            program,
            vec![Act::Drag("Minutes", 56.0, 0.0), Act::Leave],
        )],
        "style_2" => vec![shot(
            program,
            vec![Act::Drag("Minutes", 72.0, 0.0), Act::Hover("Start")],
        )],
        "style_3" => vec![
            shot(
                program,
                vec![Act::Drag("Minutes", -36.0, 0.0), Act::Hover("Reset")],
            ),
            Shot {
                part: Some(BUTTONS),
                ..shot("buttons", vec![Act::Leave])
            },
        ],
        "timer_4" => vec![shot(
            program,
            vec![Act::Drag("Minutes", -52.0, 0.0), Act::Leave],
        )],
        "dial_2" => vec![shot(program, vec![Act::Drag("Minutes", 0.0, -64.0)])],
        "focus" => vec![shot(
            program,
            vec![Act::Drag("Minutes", 0.0, -100.0), Act::Leave],
        )],
        "leadline" => leadline(),
        "playhouse" => vec![shot(
            program,
            vec![
                Act::Click("Stalls F25, 42 pounds"),
                Act::Click("Stalls F24, 42 pounds"),
            ],
        )],
        "depth_1" | "depth_2" => vec![only_button(program, Size::new(110.0, 84.0))],
        "depth_3" => vec![only_button(program, Size::new(175.0, 123.0))],
        "panel_2" => vec![shot(program, vec![Act::Drag("Sail", 18.0, -62.0)])],
        "water_1" => vec![shot(program, vec![Act::Wait(SETTLED)])],
        "tide" => vec![shot(
            program,
            vec![
                Act::Drag("Sail", -62.0, 38.0),
                Act::Leave,
                Act::Wait(SETTLED),
            ],
        )],
        "depth_4" => vec![bare(program, vec![])],
        "wheel" => vec![
            bare(program, vec![]),
            bare("wheel-picked", vec![Act::ClickAt(497.0, 543.0), Act::Leave]),
        ],
        "list" => vec![shot(
            program,
            vec![
                Act::Click("Item 2"),
                Act::Click("Item 5"),
                Act::Scroll("Item 5", 0.0, 1_800_000.0),
                Act::Click("Item 50003"),
                Act::Leave,
            ],
        )],
        "looks" => vec![shot(program, vec![Act::Click("Play"), Act::Leave])],
        "console" => vec![shot(
            program,
            vec![
                Act::Click("Launch"),
                Act::Click("Launch"),
                Act::Click("Launch"),
                Act::Leave,
            ],
        )],
        "notes_1" => vec![shot(
            program,
            vec![Act::Click("Notes"), Act::Type(NOTE), Act::Leave],
        )],
        "notes_2" => vec![shot(
            program,
            vec![
                Act::Click("Notes"),
                Act::Type(NOTE),
                Act::Click("File"),
                Act::Hover("Save"),
                Act::Wait(OPEN),
            ],
        )],
        "notes_3" => vec![shot(
            program,
            vec![
                Act::Click("Notes"),
                Act::Type(NOTE),
                Act::Close,
                Act::Leave,
                Act::Wait(OPEN),
            ],
        )],
        "seedbook" => vec![shot(
            program,
            vec![Act::Click("Cherokee Purple tomato"), Act::Leave],
        )],
        "seeds_1" => vec![shot(program, vec![Act::Click("Carrot Nantes"), Act::Leave])],
        "seeds_2" => vec![shot(
            program,
            vec![
                Act::Click("Packets"),
                Act::Click("Packets"),
                Act::Click("Carrot Nantes"),
                Act::RightClick("Carrot Nantes"),
                Act::Hover("Sow a packet"),
                Act::Wait(OPEN),
            ],
        )],
        "seeds_3" => vec![shot(program, vec![Act::Click("Vegetable"), Act::Leave])],
        "tour_choices" => vec![
            shot(program, vec![Act::Hover("Print"), Act::Wait(TOLD)]),
            shot(
                "choices-open",
                vec![Act::ClickAt(100.0, 65.0), Act::Hover("A5"), Act::Wait(OPEN)],
            ),
        ],
        "tour_tabs" => vec![shot(program, vec![Act::Click("Sound"), Act::Leave])],
        "tour_controls" => vec![shot(program, vec![Act::Click("Save"), Act::Leave])],
        _ => vec![shot(program, vec![])],
    }
}

fn shot(name: impl Into<String>, acts: Vec<Act>) -> Shot {
    Shot {
        name: name.into(),
        acts,
        size: None,
        finds_buttons: false,
        is_bare: false,
        has_photos: false,
        part: None,
    }
}

fn bare(name: &str, acts: Vec<Act>) -> Shot {
    Shot {
        is_bare: true,
        ..shot(name, acts)
    }
}

/// A program whose window is empty but for a button, without that empty part.
fn only_button(program: &str, size: Size) -> Shot {
    Shot {
        size: Some(size),
        ..bare(program, vec![])
    }
}

/// The whole dive planner, and one jellyfish in it.
fn leadline() -> Vec<Shot> {
    let photo = |name: &str, acts, part| Shot {
        has_photos: true,
        part,
        ..shot(name, acts)
    };
    let settled = vec![Act::Leave, Act::Wait(SETTLED)];
    vec![
        photo("leadline", settled, None),
        photo("jelly", vec![], Some(JELLY)),
    ]
}

/// The counter at every number, with its button alone, under the mouse and held down.
fn counter() -> Vec<Shot> {
    let small = |shot: Shot| Shot {
        size: Some(Size::new(360.0, 150.0)),
        finds_buttons: true,
        ..shot
    };
    let mut shots = Vec::new();
    for count in 0..=MOST_CLICKS {
        // Letting go of the button counts, from the second round on.
        let acts = vec![Act::Release, Act::Leave];
        shots.push(small(shot(format!("counter-{count}"), acts)));
        shots.push(small(shot(
            format!("counter-{count}-over"),
            vec![Act::Hover("Add one")],
        )));
        shots.push(small(shot(
            format!("counter-{count}-down"),
            vec![Act::Press("Add one")],
        )));
    }
    shots
}
