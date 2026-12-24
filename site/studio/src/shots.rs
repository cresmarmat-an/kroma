//! Which pictures are taken of which program, and what happens in the window before each.

use real_kroma::Size;

/// Something a user does.
pub enum Act {
    Click(&'static str),
    Hover(&'static str),
    Drag(&'static str, f32, f32),
    Scroll(&'static str, f32, f32),
    /// Clicks a place, for controls that aren't boxes.
    ClickAt(f32, f32),
    /// Holds a control down, until [`Act::Release`].
    Press(&'static str),
    Release,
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
}

/// How far the counter on the home page counts.
const MOST_CLICKS: usize = 9;

/// The pictures of a program. One that isn't named here gets a single picture of its start.
pub fn of(program: &str) -> Vec<Shot> {
    match program {
        "counter" => counter(),
        "timer_2" => vec![shot(program, vec![Act::Click("Start"), Act::Leave])],
        "timer_3" => vec![shot(
            program,
            vec![Act::Drag("Minutes", 28.0, 0.0), Act::Leave],
        )],
        "dial_2" => vec![shot(program, vec![Act::Drag("Minutes", 0.0, -64.0)])],
        "style_2" => vec![shot(program, vec![Act::Hover("Start")])],
        "style_3" => vec![shot(program, vec![])],
        "wheel" => vec![
            shot(program, vec![]),
            shot("wheel-picked", vec![Act::ClickAt(497.0, 543.0), Act::Leave]),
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
    }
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
