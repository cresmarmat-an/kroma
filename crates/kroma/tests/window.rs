//! What an app and its window tell each other.

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use kroma::testing::{Event, TestError, Tester};

#[test]
fn shortcuts_reach_the_app_and_leave_typing_alone() -> Result<(), TestError> {
    let (saved, count) = mpsc::channel();
    let mut name = String::from("Ana");
    let mut app = Tester::new(move |ui| {
        for keys in ["Ctrl+S", "Delete"] {
            if ui.shortcut(keys) {
                saved.send(keys).expect("the test listens");
            }
        }
        ui.text_field("Name", &mut name);
    });
    app.shortcut("Ctrl+S");
    app.shortcut("Ctrl+Shift+S");
    app.shortcut("Delete");
    app.click("Name")?;
    app.shortcut("Delete");
    app.shortcut("Ctrl+S");
    assert_eq!(
        count.try_iter().collect::<Vec<_>>(),
        ["Ctrl+S", "Delete", "Ctrl+S"]
    );
    Ok(())
}

#[test]
#[should_panic(expected = "\"Strg+S\" is no key combination")]
fn a_misspelled_shortcut_is_noticed_at_once() {
    Tester::new(|ui| {
        ui.shortcut("Strg+S");
    });
}

#[test]
fn news_from_another_thread_wakes_the_window() {
    let (give, take) = mpsc::channel();
    let mut words = String::from("Loading");
    let (hand_over, waker) = mpsc::channel();
    let mut app = Tester::new(move |ui| {
        hand_over.send(ui.waker()).ok();
        if let Ok(news) = take.try_recv() {
            words = news;
        }
        ui.text(&words);
    });
    let waker = waker.recv().expect("the app gave it away");
    let load = std::thread::spawn(move || {
        give.send(String::from("Loaded")).expect("the app listens");
        waker.wake();
    });
    load.join().expect("the thread ends");
    app.wait(Duration::from_millis(50));
    assert!(app.has("Loaded"));
}

#[test]
fn an_app_can_hold_the_window_open() -> Result<(), TestError> {
    let mut plain = Tester::new(|ui| {
        ui.text("Nothing to lose");
    });
    plain.send(&[Event::CloseAsked]);
    assert!(plain.asks().close);

    let mut asking = false;
    let mut app = Tester::new(move |ui| {
        asking |= ui.close_asked();
        ui.dialog("Leave?", &mut asking, |ui| {
            if ui.button("Leave").clicked() {
                ui.close_window();
            }
        });
    });
    app.send(&[Event::CloseAsked]);
    assert!(!app.asks().close);
    app.click("Leave")?;
    assert!(app.asks().close);
    Ok(())
}

#[test]
fn files_the_title_and_addresses_go_through() -> Result<(), TestError> {
    let mut app = Tester::new(|ui| {
        for file in ui.dropped_files() {
            ui.set_title(file.display().to_string());
        }
        if ui.button("Help").clicked() {
            ui.open_address("https://example.com");
            ui.set_full_screen(true);
            ui.copy("help");
        }
    });
    app.send(&[Event::Dropped(PathBuf::from("photo.png"))]);
    assert_eq!(app.asks().title.as_deref(), Some("photo.png"));
    app.click("Help")?;
    assert_eq!(app.copy().as_deref(), Some("help"));
    let asks = app.asks();
    assert_eq!(asks.address.as_deref(), Some("https://example.com"));
    assert_eq!((asks.title, asks.full_screen), (None, Some(true)));
    Ok(())
}
