//! Dialogs that are more than a title in the middle of the window.

use std::time::Duration;

use kroma::testing::{Event, Key, TestError, Tester};
use kroma::{Dialog, Role, Style};

/// A command list: a search at the top of the window, and the command that is picked.
fn commands() -> Tester {
    let all = ["Close", "Open", "Save"];
    let (mut is_open, mut words, mut at) = (false, String::new(), 0_usize);
    Tester::new(move |ui| {
        let opens = ui.button("Commands").clicked();
        is_open |= opens;
        let dialog = Dialog::new("All commands")
            .heading(false)
            .top(48.0)
            .widest(600.0)
            .style(Style::new().padding(0.0, 0.0));
        ui.dialog_with(dialog, &mut is_open, |ui| {
            let mut field = ui.text_field("Search", &mut words).width(600.0);
            if opens {
                field.request_focus();
            }
            if ui.repeating_shortcut("Down") {
                at = (at + 1) % all.len();
            }
            if ui.repeating_shortcut("Up") {
                at = (at + all.len() - 1) % all.len();
            }
            ui.text(format!("Picked: {}", all[at]));
        });
    })
}

#[test]
fn a_dialog_can_bring_its_own_head_and_lie_at_the_top() -> Result<(), TestError> {
    let mut app = commands();
    app.click("Commands")?;
    let elements = app.elements();
    let dialog = elements.iter().find(|element| element.role == Role::Dialog);
    let dialog = dialog.expect("the dialog shows");
    assert_eq!(
        &*dialog.label, "All commands",
        "screen readers still say it"
    );
    assert!(elements.iter().all(|element| element.role != Role::Heading));
    assert_eq!((dialog.area.y, dialog.area.width), (48.0, 600.0));
    assert_eq!(dialog.area.x, (720.0 - 600.0) / 2.0);
    let field = app.area("Search")?;
    assert_eq!((field.x, field.y), (dialog.area.x, dialog.area.y));
    // The rest is as with every dialog.
    app.key(Key::Escape);
    assert!(!app.has("Search"));
    Ok(())
}

#[test]
fn a_list_below_a_search_goes_up_and_down() -> Result<(), TestError> {
    let mut app = commands();
    app.click("Commands")?;
    app.type_text("sa");
    app.shortcut("Down");
    assert!(app.has("Picked: Open"));
    let down = "Down".parse().expect("the keys are right");
    app.send(&[Event::KeysAgain(down)]);
    assert!(app.has("Picked: Save"));
    app.shortcut("Up");
    assert!(app.has("Picked: Open"));
    app.type_text("v");
    assert_eq!(app.text("Search")?, "sav", "the keyboard never left it");
    Ok(())
}

#[test]
fn a_text_with_many_lines_keeps_its_arrow_keys() -> Result<(), TestError> {
    let (mut words, mut presses) = (String::from("one\ntwo"), 0);
    let mut app = Tester::new(move |ui| {
        presses += u32::from(ui.shortcut("Down"));
        ui.text_area("Notes", &mut words);
        ui.text(format!("Pressed {presses}"));
    });
    app.click("Notes")?;
    app.shortcut("Down");
    assert!(app.has("Pressed 0"));
    Ok(())
}

#[test]
fn a_test_can_wait_for_what_the_app_waits_for() {
    let mut runs = 0;
    let mut app = Tester::new(move |ui| {
        runs += 1;
        ui.text(format!("Run {runs}"));
        ui.wake_after(Duration::from_secs(1));
    });
    assert!(app.has("Run 1"));
    app.wait(Duration::from_millis(900));
    assert!(app.has("Run 1"), "it is too early");
    app.wait(Duration::from_millis(200));
    assert!(app.has("Run 2"));
    app.wait(Duration::from_secs(3));
    assert!(app.has("Run 4") || app.has("Run 5"));
}
