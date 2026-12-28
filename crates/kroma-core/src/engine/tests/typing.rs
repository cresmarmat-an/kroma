//! Elements that take in typing by themselves.

use std::panic::Location;

use super::*;
use crate::typing::Typing;
use crate::window::WindowSettings;

/// Where the element draws its caret, from its top left corner.
const CARET: Area = Area {
    x: 3.0,
    y: 2.0,
    width: 1.0,
    height: 10.0,
};

/// Adds something to write in and says what came since the last time.
fn page(ui: &mut Builder, name: &str) -> String {
    let page = button(ui, name);
    ui.set_caret(page, CARET);
    let letters = |typing| match typing {
        Typing::Text(letters) => letters.to_string(),
        _ => String::new(),
    };
    ui.typed(page).into_iter().map(letters).collect()
}

#[test]
fn the_caret_blinks_where_the_app_draws_it() {
    let mut engine = Engine::new(Theme::dark().motion(0.0));
    let mut view = |ui: &mut Builder| {
        page(ui, "Page");
    };
    let drawn = frame(&mut engine, &mut view);
    assert_eq!(drawn.blink_after, None);
    assert_eq!(engine.caret(), None);
    assert!(!engine.is_editing());

    click(&mut engine, FIRST);
    assert!(engine.is_editing() && engine.repeats_enter());
    let drawn = frame(&mut engine, &mut view);
    assert!(drawn.blink_after.is_some());
    // The button grows under the mouse, and the caret with it.
    engine.handle(Event::Moved(Pointer::Mouse, Point::new(390.0, 290.0)));
    frame(&mut engine, &mut view);
    let area = engine.targets[0].area;
    let caret = Area {
        x: area.x + CARET.x,
        y: area.y + CARET.y,
        ..CARET
    };
    assert_eq!(engine.caret(), Some(caret));

    engine.handle(Event::Blurred);
    assert_eq!(frame(&mut engine, &mut view).blink_after, None);
    assert_eq!(engine.caret(), None);
}

#[test]
fn typing_goes_to_the_window_that_the_system_gives_it_to() {
    let mut engine = Engine::new(Theme::dark().motion(0.0));
    let (mut main, mut other) = (String::new(), String::new());
    let mut view = |ui: &mut Builder| {
        main.push_str(&page(ui, "Main"));
        let settings = WindowSettings::new("Other".to_owned());
        ui.open_window(Location::caller(), settings, &mut true, |ui| {
            other.push_str(&page(ui, "Other"));
        });
    };
    frame(&mut engine, &mut view);
    let key = engine.windows()[0].0;
    click(&mut engine, FIRST);
    let window = engine.at_mut(key).expect("the window is open");
    click(window, FIRST);
    window.handle(Event::Typed("there".into()));
    engine.handle(Event::Typed("here".into()));
    frame(&mut engine, &mut view);
    assert_eq!((main.as_str(), other.as_str()), ("here", "there"));
}
