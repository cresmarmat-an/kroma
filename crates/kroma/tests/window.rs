//! What an app and its window tell each other.

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use kroma::testing::{Event, Key, Pointer, TestError, Tester};
use kroma::{Style, Theme};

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

/// A window with a title bar of its own.
fn with_own_bar() -> Tester {
    let mut name = String::new();
    let mut asks = false;
    Tester::new(move |ui| {
        ui.margin(0.0);
        ui.bar(|ui| {
            ui.text("Studio");
            ui.spacer();
            ui.window_buttons();
        })
        .moves_window();
        ui.text_field("Name", &mut name);
        ui.checkbox("Ask before closing", &mut asks);
        if asks && ui.close_asked() {
            ui.set_title("Really?");
        }
    })
}

#[test]
fn a_bar_of_the_app_moves_the_window() -> Result<(), TestError> {
    let mut app = with_own_bar();
    app.click("Name")?;
    app.hover("Studio")?;
    app.send(&[Event::Down(Pointer::Mouse), Event::Up(Pointer::Mouse)]);
    assert!(app.asks().drag);
    app.type_text("Ana");
    assert_eq!(app.text("Name")?, "Ana", "the field keeps the keyboard");
    app.send(&[
        Event::DownAgain(Pointer::Mouse, 2),
        Event::Up(Pointer::Mouse),
    ]);
    let asks = app.asks();
    assert_eq!((asks.maximized, asks.drag), (Some(true), false));
    // The keyboard goes past the bar itself, and through its buttons.
    app.key(Key::Tab);
    app.key(Key::Tab);
    app.key(Key::Enter);
    assert!(app.asks().minimize);
    Ok(())
}

#[test]
fn window_buttons_do_what_the_system_ones_do() -> Result<(), TestError> {
    let mut app = with_own_bar();
    app.click("Minimize")?;
    assert!(app.asks().minimize);
    app.click("Maximize")?;
    let asks = app.asks();
    assert_eq!((asks.maximized, asks.drag), (Some(true), false));
    app.click("Ask before closing")?;
    app.click("Close")?;
    let asks = app.asks();
    assert_eq!(
        (asks.close, asks.title.as_deref()),
        (false, Some("Really?"))
    );
    app.click("Ask before closing")?;
    app.click("Close")?;
    assert!(app.asks().close);
    Ok(())
}

#[test]
fn what_is_pasted_reaches_the_app_outside_text_fields() -> Result<(), TestError> {
    let mut name = String::new();
    let (mut texts, mut pictures) = (Vec::new(), 0);
    let mut open = false;
    let mut app = Tester::new(move |ui| {
        texts.extend(ui.pasted_text());
        pictures += usize::from(ui.pasted_image().is_some());
        ui.text_field("Name", &mut name);
        ui.text(format!("{} and {pictures}", texts.join(",")));
        open |= ui.button("Ask").clicked();
        ui.dialog("Question", &mut open, |ui| {
            ui.button("Answer");
        });
    });
    let picture = kroma::Image::from_rgba(1, 1, vec![9; 4]).expect("one pixel");
    let (text, picture) = (Event::Pasted("a".into()), Event::PastedImage(picture));
    app.send(&[text.clone(), picture.clone()]);
    assert!(app.has("a and 1"));
    // A field takes text for itself. A picture means nothing to it, so the app still gets that.
    app.click("Name")?;
    app.send(&[text.clone(), picture.clone()]);
    assert_eq!(app.text("Name")?, "a");
    assert!(app.has("a and 2"));
    app.click("Ask")?;
    app.send(&[text, picture]);
    assert!(app.has("a and 2"), "the dialog is in front");
    Ok(())
}

#[test]
fn the_margin_of_the_app_comes_before_the_one_of_the_theme() -> Result<(), TestError> {
    let theme = Theme::light().control("window", Style::new().padding(40.0, 30.0));
    for (margin, corner) in [(None, (40.0, 30.0)), (Some(5.0), (5.0, 5.0))] {
        let app = Tester::new(move |ui| {
            if let Some(margin) = margin {
                ui.margin(margin);
            }
            ui.button("Save");
        })
        .theme(theme.clone());
        let area = app.area("Save")?;
        assert_eq!((area.x, area.y), corner);
    }
    Ok(())
}

#[test]
fn a_shortcut_repeats_only_if_the_app_wants_that() {
    let (send, heard) = mpsc::channel();
    let mut app = Tester::new(move |ui| {
        if ui.shortcut("Ctrl+S") {
            send.send("save").expect("the test listens");
        }
        if ui.repeating_shortcut("Alt+Up") {
            send.send("up").expect("the test listens");
        }
    });
    for keys in ["Ctrl+S", "Alt+Up"] {
        let parsed = || keys.parse().expect("the keys are right");
        app.send(&[Event::Keys(parsed())]);
        for _ in 0..3 {
            app.send(&[Event::KeysAgain(parsed())]);
        }
    }
    let heard: Vec<_> = heard.try_iter().collect();
    assert_eq!(heard, ["save", "up", "up", "up", "up"]);
}

#[test]
fn more_held_keys_make_shortcuts_that_typing_does_not_take() -> Result<(), TestError> {
    let (send, heard) = mpsc::channel();
    let all = [
        "Ctrl+Alt+S",
        "Ctrl+Alt+Up",
        "Ctrl+Alt+V",
        "Ctrl+Shift+V",
        "Ctrl+Shift+X",
        "Ctrl+Shift+C",
    ];
    let mut words = String::from("keep this");
    let mut app = Tester::new(move |ui| {
        for keys in all {
            if ui.shortcut(keys) {
                send.send(keys).expect("the test listens");
            }
        }
        ui.text_area("Notes", &mut words);
    });
    app.click("Notes")?;
    app.shortcut("Ctrl+A");
    for keys in all {
        app.shortcut(keys);
    }
    assert_eq!(heard.try_iter().collect::<Vec<_>>(), all);
    assert_eq!(app.text("Notes")?, "keep this");
    Ok(())
}

#[test]
fn cutting_with_shift_works_where_the_app_has_no_other_use_for_it() -> Result<(), TestError> {
    let mut words = String::from("take this");
    let mut app = Tester::new(move |ui| {
        ui.text_area("Notes", &mut words);
    });
    app.click("Notes")?;
    app.shortcut("Ctrl+A");
    app.shortcut("Ctrl+Alt+X");
    assert_eq!(app.text("Notes")?, "take this");
    app.shortcut("Ctrl+Shift+X");
    assert_eq!(app.text("Notes")?, "");
    Ok(())
}

#[test]
fn an_app_hears_when_its_window_loses_the_keyboard() {
    let (send, heard) = mpsc::channel();
    let mut before = true;
    let mut app = Tester::new(move |ui| {
        let now = ui.has_focus();
        if now != before {
            send.send(now).expect("the test listens");
        }
        before = now;
    });
    app.send(&[Event::Blurred, Event::Blurred, Event::Returned]);
    assert_eq!(heard.try_iter().collect::<Vec<_>>(), [false, true]);
}
