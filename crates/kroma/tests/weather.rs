//! Finds its way through a hundred thousand lines, as in the weather example.

#[path = "../examples/weather/drum.rs"]
mod drum;
#[path = "../examples/weather/ink.rs"]
mod ink;
#[path = "../examples/weather/paper.rs"]
mod paper;
#[path = "../examples/weather/record.rs"]
mod record;
#[path = "../examples/weather/station.rs"]
mod station;

use std::time::Duration;

use kroma::testing::{Key, TestError, Tester};
use record::{DAY, Date, HOURS};
use station::Station;

fn app() -> Tester {
    let mut station = Station::new();
    let app = Tester::new(move |ui| station.show(ui))
        .theme(ink::theme())
        .window(1180.0, 760.0, 1.0);
    ink::FILES
        .into_iter()
        .fold(app, |app, file| app.add_font(file))
}

/// Whether a line of the paper or the card starts with these words.
fn shows(app: &Tester, words: &str) -> bool {
    let elements = app.elements();
    elements
        .iter()
        .any(|element| element.label.starts_with(words))
}

#[test]
fn the_calendar_knows_leap_years() {
    let day = |days: usize| Date::of(days * DAY).to_string();
    assert_eq!(day(0), "Thu 1 Jan 2015");
    assert_eq!(day(365 + 59), "Mon 29 Feb 2016");
    assert_eq!(day(365 + 60), "Tue 1 Mar 2016");
    assert_eq!(Date::of(HOURS - 1).to_string(), "Fri 29 May 2026");
    assert_eq!(Date::find("2015-01-02"), Some(DAY + DAY / 2));
    assert_eq!(Date::find("2015-02-30"), None);
    assert_eq!(Date::find("soon"), None);
}

#[test]
fn a_typed_day_comes_into_view() -> Result<(), TestError> {
    let mut app = app();
    app.click("Go to a day")?;
    app.type_text("2020-02-29");
    app.key(Key::Enter);
    assert!(shows(&app, "Sat 29 Feb 2020, 12:00"));

    app.shortcut("Ctrl+A");
    app.type_text("2031-01-01");
    app.click("Find")?;
    assert!(shows(&app, "The log runs from"));
    Ok(())
}

#[test]
fn turning_the_drum_brings_the_paper_along() -> Result<(), TestError> {
    let mut app = app();
    app.click("Go to a day")?;
    app.type_text("2020-02-29");
    app.key(Key::Enter);
    let elements = app.elements();
    let drum = elements
        .iter()
        .find(|element| element.label.starts_with("Drum"))
        .expect("there is a drum");
    // Ten days of paper to the right are ten days back.
    app.drag(&drum.label, 10.0 * 24.0 * 2.4, 0.0)?;
    assert!(shows(&app, "Wed 19 Feb 2020, 12:00"));
    Ok(())
}

#[test]
fn only_the_lines_on_screen_are_made() {
    let lines = app()
        .elements()
        .iter()
        .filter(|element| element.label.contains(":00, "))
        .count();
    assert!((25..80).contains(&lines), "{lines} lines were made");
}

#[test]
fn the_drum_comes_to_rest() -> Result<(), TestError> {
    let mut app = app();
    app.click("Go to a day")?;
    app.type_text("2026-05-29");
    app.key(Key::Enter);
    app.wait(Duration::from_secs(2));
    assert!(!app.is_moving());
    Ok(())
}
