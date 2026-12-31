//! Several windows that one piece of code describes.

use std::cell::Cell;
use std::panic::Location;

use super::*;
use crate::window::{Catches, WindowSettings};

fn open(ui: &mut Builder, title: &str, open: &mut bool, content: impl FnOnce(&mut Builder)) {
    let settings = WindowSettings::new(title.to_owned());
    ui.key(title);
    ui.open_window(Location::caller(), settings, open, content);
}

fn key_of(engine: &Engine, title: &str) -> WindowKey {
    let windows = engine.windows();
    let found = windows
        .iter()
        .find(|(_, settings)| settings.title == title)
        .expect("the window is open");
    found.0
}

fn click_in(engine: &mut Engine, key: WindowKey, at: Point) {
    let window = engine.at_mut(key).expect("the window is open");
    window.handle(Event::Moved(Pointer::Mouse, at));
    window.handle(Event::Down(Pointer::Mouse));
    window.handle(Event::Up(Pointer::Mouse));
}

fn labels(engine: &Engine, key: WindowKey) -> Vec<String> {
    let nodes = engine.at(key).expect("the window is open").semantics();
    nodes.iter().skip(1).map(|n| n.label.to_string()).collect()
}

#[test]
fn a_window_opens_shares_what_the_app_knows_and_closes() {
    let mut engine = Engine::new(Theme::dark().motion(0.0));
    let (mut is_open, mut count) = (false, 0);
    let mut view = move |ui: &mut Builder| {
        let main = button(ui, &format!("Open{}", "!".repeat(count)));
        is_open |= ui.interaction(main).clicks > 0;
        open(ui, "More", &mut is_open, |ui| {
            let more = button(ui, &format!("Add to {count}"));
            count += usize::from(ui.interaction(more).clicks > 0);
        });
    };
    frame(&mut engine, &mut view);
    assert!(engine.windows().is_empty());

    click_in(&mut engine, WindowKey::MAIN, FIRST);
    frame(&mut engine, &mut view);
    let more = key_of(&engine, "More");
    assert_eq!(labels(&engine, more), ["Add to 0"]);

    click_in(&mut engine, more, FIRST);
    let drawn = engine.frame_in(more, &mut view, &mut Blocks, VIEWPORT, FRAME);
    assert!(drawn.is_some());
    assert_eq!(labels(&engine, more), ["Add to 1"]);
    assert_eq!(
        labels(&engine, WindowKey::MAIN),
        ["Open!"],
        "the main window shows what changed in the other one"
    );
    assert_eq!(engine.take_changed(&mut Blocks), [WindowKey::MAIN]);
    assert!(engine.take_changed(&mut Blocks).is_empty());

    let window = engine.at_mut(more).expect("the window is open");
    window.handle(Event::CloseAsked);
    frame(&mut engine, &mut view);
    assert!(engine.windows().is_empty());
    assert!(!engine.take_asks().close, "the app itself stays open");
}

#[test]
fn a_window_that_the_app_keeps_stays_as_it_is() {
    let mut engine = Engine::new(Theme::dark().motion(0.0));
    let mut view = |ui: &mut Builder| {
        open(ui, "Always", &mut true, |ui| {
            let id = ui.open_id();
            let runs = ui.recall(id).unwrap_or(0.0) + 1.0;
            ui.remember(id, runs);
        });
    };
    frame(&mut engine, &mut view);
    let key = key_of(&engine, "Always");
    engine.at_mut(key).expect("open").handle(Event::CloseAsked);
    frame(&mut engine, &mut view);
    assert_eq!(key_of(&engine, "Always"), key);
    let memory = &engine.at(key).expect("open").memory;
    assert!(memory.values().all(|runs| *runs >= 2.0), "it forgot itself");
}

#[test]
fn a_window_can_ask_before_it_closes_and_close_itself() {
    let mut engine = Engine::new(Theme::dark().motion(0.0));
    let (mut is_open, mut asking) = (true, false);
    let mut view = move |ui: &mut Builder| {
        open(ui, "Notes", &mut is_open, |ui| {
            asking |= ui.close_asked();
            let sure = button(ui, if asking { "Sure" } else { "Text" });
            if ui.interaction(sure).clicks > 0 {
                ui.asks().close = true;
            }
        });
    };
    frame(&mut engine, &mut view);
    let notes = key_of(&engine, "Notes");
    let window = engine.at_mut(notes).expect("the window is open");
    window.handle(Event::CloseAsked);
    frame(&mut engine, &mut view);
    assert_eq!(labels(&engine, notes), ["Sure"]);
    click_in(&mut engine, notes, FIRST);
    frame(&mut engine, &mut view);
    assert!(engine.windows().is_empty());
}

#[test]
fn windows_from_a_loop_and_from_inside_others_are_told_apart() {
    let mut engine = Engine::new(Theme::dark());
    let mut view = |ui: &mut Builder| {
        for _ in 0..2 {
            let settings = WindowSettings::new("Same".to_owned());
            ui.open_window(Location::caller(), settings, &mut true, |ui| {
                open(ui, "Inner", &mut true, |ui| {
                    button(ui, "Deep");
                });
            });
        }
    };
    frame(&mut engine, &mut view);
    let keys: Vec<WindowKey> = engine.windows().iter().map(|(key, _)| *key).collect();
    assert_eq!(keys.len(), 4);
    for (index, key) in keys.iter().enumerate() {
        assert!(!keys[..index].contains(key), "two windows have one name");
    }
    assert_eq!(labels(&engine, keys[1]), ["Deep"]);
    frame(&mut engine, &mut view);
    let again: Vec<WindowKey> = engine.windows().iter().map(|(key, _)| *key).collect();
    assert_eq!(again, keys);
}

#[test]
fn only_the_window_with_the_keyboard_hears_a_shortcut() {
    let mut engine = Engine::new(Theme::dark());
    let heard = RefCell::new(Vec::new());
    let mut view = |ui: &mut Builder| {
        let save = || "Ctrl+S".parse().expect("the keys are right");
        if ui.pressed_keys(save(), false) {
            heard.borrow_mut().push("main");
        }
        open(ui, "Other", &mut true, |ui| {
            if ui.pressed_keys(save(), false) {
                heard.borrow_mut().push("other");
            }
        });
    };
    engine.frame(&mut view, &mut Blocks, VIEWPORT, FRAME);
    let other = key_of(&engine, "Other");
    let keys = Event::Keys("Ctrl+S".parse().expect("the keys are right"));
    assert!(engine.at_mut(other).expect("open").handle(keys));
    engine.frame(&mut view, &mut Blocks, VIEWPORT, FRAME);
    assert_eq!(*heard.borrow(), ["other"]);
}

#[test]
fn a_theme_comes_from_where_the_window_was_opened_unless_it_has_its_own() {
    let mut engine = Engine::new(Theme::dark());
    let mut view = |ui: &mut Builder| {
        let light = Rc::new(Theme::light());
        ui.with_theme(light, |ui| open(ui, "Light", &mut true, |_| ()));
        open(ui, "Own", &mut true, |ui| ui.set_theme(Theme::light()));
        open(ui, "Same", &mut true, |_| ());
    };
    frame(&mut engine, &mut view);
    let theme = |title| {
        let window = engine.at(key_of(&engine, title)).expect("open");
        (*window.theme).clone()
    };
    assert!(theme("Light") == Theme::light());
    assert!(theme("Own") == Theme::light());
    assert!(theme("Same") == Theme::dark());
}

#[test]
fn moving_one_window_on_does_not_move_the_others() {
    let mut engine = Engine::new(Theme::dark());
    let seconds = RefCell::new((0.0, 0.0));
    let mut view = |ui: &mut Builder| {
        seconds.borrow_mut().0 += ui.animate();
        open(ui, "Fast", &mut true, |ui| {
            seconds.borrow_mut().1 += ui.animate();
        });
    };
    engine.frame(&mut view, &mut Blocks, VIEWPORT, FRAME);
    let fast = key_of(&engine, "Fast");
    let before = seconds.borrow().0;
    for _ in 0..10 {
        engine.frame_in(fast, &mut view, &mut Blocks, VIEWPORT, FRAME);
    }
    let (main, other) = *seconds.borrow();
    assert_eq!(main, before);
    assert!((other - 0.16).abs() < 0.001, "{other} seconds passed");
}

#[test]
fn a_see_through_window_draws_nothing_behind_everything() {
    let mut engine = Engine::new(Theme::dark());
    let mut view = |ui: &mut Builder| {
        let settings = WindowSettings {
            transparent: true,
            catches: Catches::Contents,
            ..WindowSettings::new("Clear".to_owned())
        };
        ui.open_window(Location::caller(), settings, &mut true, |ui| {
            button(ui, "Solid");
        });
    };
    frame(&mut engine, &mut view);
    let clear = key_of(&engine, "Clear");
    let drawn = engine.frame_in(clear, &mut view, &mut Blocks, VIEWPORT, FRAME);
    let drawn = drawn.expect("the window is open");
    assert_eq!(drawn.background.opacity, 0.0);
    let window = engine.at(clear).expect("the window is open");
    assert!(window.is_solid_at(FIRST));
    assert!(!window.is_solid_at(Point::new(300.0, 200.0)));
}

#[test]
fn a_phone_opens_no_second_window_and_says_so() {
    let mut engine = Engine::new(Theme::dark());
    engine.allow_one_window();
    let is_open = RefCell::new(true);
    let mut view = |ui: &mut Builder| {
        open(ui, "More", &mut is_open.borrow_mut(), |_| ());
    };
    engine.frame(&mut view, &mut Blocks, VIEWPORT, FRAME);
    assert!(engine.windows().is_empty());
    assert!(!*is_open.borrow());
}

#[test]
fn an_app_hears_about_its_place_only_if_it_asks() {
    let mut engine = Engine::new(Theme::dark());
    let runs = RefCell::new(0);
    let asks = RefCell::new(false);
    let mut view = |ui: &mut Builder| {
        *runs.borrow_mut() += 1;
        if *asks.borrow() {
            ui.position();
            ui.screens();
        }
    };
    engine.frame(&mut view, &mut Blocks, VIEWPORT, FRAME);
    engine.set_position(None, Some(Point::new(5.0, 5.0)));
    assert!(!engine.is_stale() && !engine.wants_screens());
    *asks.borrow_mut() = true;
    engine.refresh();
    engine.update(&mut view, &mut Blocks);
    engine.set_position(None, Some(Point::new(9.0, 5.0)));
    assert!(engine.is_stale() && engine.wants_screens());
    let before = *runs.borrow();
    engine.update(&mut view, &mut Blocks);
    // Once with the news, and once for what came before the code that asked for it.
    assert_eq!(*runs.borrow(), before + 2);
    assert!(!engine.is_stale());
}

#[test]
fn what_comes_first_knows_where_a_later_window_is() {
    let mut engine = Engine::new(Theme::dark());
    let place = Cell::new(None);
    let shown = Cell::new(None);
    let mut view = |ui: &mut Builder| {
        shown.set(place.get());
        let settings = WindowSettings::new("Grip".to_owned());
        ui.open_window(Location::caller(), settings, &mut true, |ui| {
            place.set(ui.position());
        });
    };
    engine.frame(&mut view, &mut Blocks, VIEWPORT, FRAME);
    let key = engine.windows()[0].0;
    let there = Some(Point::new(40.0, 80.0));
    let grip = engine.at_mut(key).expect("it is open");
    grip.set_position(None, there);
    engine.update(&mut view, &mut Blocks);
    assert_eq!(shown.get(), there);
}
