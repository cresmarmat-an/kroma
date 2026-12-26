//! Menus, drop-down lists, dialogs and the few words beside a control.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use kroma::testing::{Event, Key, Pointer, TestError, Tester};
use kroma::{Point, Ui};

const MOMENT: Duration = Duration::from_millis(400);

/// Hears what an app did.
#[derive(Clone, Default)]
struct Log(Rc<RefCell<Vec<String>>>);

impl Log {
    fn note(&self, words: &str) {
        self.0.borrow_mut().push(words.to_owned());
    }

    fn take(&self) -> Vec<String> {
        self.0.take()
    }
}

fn file_menu(ui: &mut Ui, log: &Log) {
    ui.menu_bar(|ui| {
        ui.menu("File", |ui| {
            for name in ["New", "Open"] {
                if ui.item(name).clicked() {
                    log.note(name);
                }
            }
            ui.submenu("Recent", |ui| {
                if ui.item("Letter").clicked() {
                    log.note("Letter");
                }
            });
            ui.item("Save").disabled(true);
        });
        ui.menu("Edit", |ui| {
            ui.item("Undo");
        });
    });
    if ui.button("Behind").clicked() {
        log.note("Behind");
    }
}

fn with_menus() -> (Tester, Log) {
    let log = Log::default();
    let wrote = log.clone();
    (Tester::new(move |ui| file_menu(ui, &wrote)), log)
}

#[test]
fn picking_something_in_a_menu_closes_it() -> Result<(), TestError> {
    let (mut app, log) = with_menus();
    assert!(!app.has("Open"));
    app.click("File")?;
    app.click("Open")?;
    assert_eq!(log.take(), ["Open"]);
    assert!(!app.has("Open"));
    Ok(())
}

#[test]
fn a_click_beside_a_menu_only_closes_it() -> Result<(), TestError> {
    let (mut app, log) = with_menus();
    let behind = app.area("Behind")?.center();
    app.click("File")?;
    let far = Point::new(behind.x, 400.0);
    for at in [far, behind] {
        app.send(&[
            Event::Moved(Pointer::Mouse, at),
            Event::Down(Pointer::Mouse),
            Event::Up(Pointer::Mouse),
        ]);
    }
    assert!(!app.has("Open"));
    assert_eq!(log.take(), ["Behind"]);
    Ok(())
}

#[test]
fn the_keyboard_goes_through_menus() -> Result<(), TestError> {
    let (mut app, log) = with_menus();
    app.key(Key::Tab);
    app.key(Key::Enter);
    assert!(app.has("New"));
    // Down past what is turned off, and around to the first one again.
    for _ in 0..3 {
        app.key(Key::Down);
    }
    app.key(Key::Enter);
    assert_eq!(log.take(), ["New"]);

    app.key(Key::Enter);
    app.key(Key::Up);
    app.key(Key::Right);
    assert!(app.has("Letter"));
    app.key(Key::Left);
    assert!(!app.has("Letter") && app.has("New"));
    app.key(Key::Right);
    app.key(Key::Enter);
    assert_eq!(log.take(), ["Letter"]);

    app.key(Key::Enter);
    app.key(Key::Right);
    assert!(app.has("Undo") && !app.has("New"));
    app.key(Key::Escape);
    assert!(!app.has("Undo"));
    Ok(())
}

#[test]
fn escape_closes_one_menu_at_a_time() -> Result<(), TestError> {
    let (mut app, _) = with_menus();
    app.click("File")?;
    app.hover("Recent")?;
    app.wait(MOMENT);
    assert!(app.has("Letter"));
    app.key(Key::Escape);
    app.wait(MOMENT);
    assert!(!app.has("Letter") && app.has("New"));
    app.key(Key::Escape);
    assert!(!app.has("New"));
    Ok(())
}

#[test]
fn the_mouse_goes_from_menu_to_menu_while_one_is_open() -> Result<(), TestError> {
    let (mut app, _) = with_menus();
    app.hover("Edit")?;
    assert!(!app.has("Undo"));
    app.click("File")?;
    app.hover("Edit")?;
    assert!(app.has("Undo") && !app.has("New"));
    Ok(())
}

#[test]
fn the_right_button_opens_a_menu_where_the_mouse_is() -> Result<(), TestError> {
    let mut app = Tester::new(|ui| {
        ui.button("Photo").context_menu(|ui| {
            ui.item("Copy");
        });
    });
    app.right_click("Photo")?;
    let mouse = app.area("Photo")?.center();
    let menu = app.area("Copy")?;
    assert!(menu.x >= mouse.x && menu.y >= mouse.y);
    assert!((menu.y - mouse.y).abs() < 20.0);
    Ok(())
}

#[test]
fn a_list_drops_down_and_shows_what_was_picked() -> Result<(), TestError> {
    let picked = Rc::new(Cell::new(0));
    let shared = picked.clone();
    let mut app = Tester::new(move |ui| {
        let mut chosen = shared.get();
        let sizes = ["Small", "Medium", "Large"];
        if ui.select("Size", &mut chosen, &sizes).changed() {
            shared.set(chosen);
        }
    });
    let before = app.area("Size")?;
    app.click("Size")?;
    app.click("Large")?;
    assert_eq!((picked.get(), app.text("Size")?), (2, "Large".to_owned()));
    assert_eq!(app.area("Size")?, before, "the width never changes");

    // It opens on what is picked, and letters go to what starts with them.
    app.key(Key::Enter);
    app.type_text("m");
    app.key(Key::Enter);
    assert_eq!(picked.get(), 1);
    Ok(())
}

#[test]
fn nothing_behind_a_dialog_can_be_used() -> Result<(), TestError> {
    let log = Log::default();
    let wrote = log.clone();
    let mut open = true;
    let mut app = Tester::new(move |ui| {
        if ui.shortcut("Ctrl+D") {
            wrote.note("shortcut behind");
        }
        if ui.button("Behind").clicked() {
            wrote.note("behind");
        }
        ui.dialog("Sure?", &mut open, |ui| {
            if ui.button("Yes").clicked() {
                wrote.note("yes");
            }
            ui.button("No");
        });
    });
    app.click("Behind")?;
    app.shortcut("Ctrl+D");
    for _ in 0..3 {
        app.key(Key::Tab);
    }
    app.key(Key::Enter);
    assert_eq!(log.take(), ["yes"]);
    app.key(Key::Escape);
    app.wait(MOMENT);
    assert!(!app.has("Yes"));
    app.shortcut("Ctrl+D");
    assert_eq!(log.take(), ["shortcut behind"]);
    Ok(())
}

#[test]
fn words_show_after_the_mouse_has_rested() -> Result<(), TestError> {
    let mut app = Tester::new(|ui| {
        ui.button("Ink").tooltip("Changes the color");
    });
    let below = app.area("Ink")?;
    let dark = |app: &mut Tester| -> Result<bool, TestError> {
        let picture = app.screenshot()?;
        let at = (below.center().x as u32, below.bottom() as u32 + 8);
        Ok(picture.pixel(at.0, at.1) != picture.pixel(700, 470))
    };
    app.hover("Ink")?;
    assert!(!dark(&mut app)?);
    app.wait(Duration::from_secs(1));
    assert!(dark(&mut app)?);
    app.press("Ink")?;
    app.wait(MOMENT);
    assert!(!dark(&mut app)?);
    let node = app
        .elements()
        .into_iter()
        .find(|node| &*node.label == "Ink");
    let tip = node.and_then(|node| node.tip);
    assert_eq!(tip.as_deref(), Some("Changes the color"));
    Ok(())
}
