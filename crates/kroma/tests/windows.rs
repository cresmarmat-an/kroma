//! Apps with more than one window.

use std::cell::Cell;
use std::rc::Rc;

use kroma::testing::{Event, Key, Pointer, TestError, Tester};
use kroma::{Color, Painter, Point, Role, State, Window};

/// A player whose settings are in a window of their own.
fn player() -> Tester {
    let (mut open, mut loud) = (false, false);
    Tester::new(move |ui| {
        ui.text(if loud { "Loud" } else { "Quiet" });
        open |= ui.button("Settings").clicked();
        ui.window("Player settings", &mut open, |ui| {
            ui.toggle("Loud music", &mut loud);
            if ui.button("Done").clicked() {
                ui.close_window();
            }
        });
        if open {
            ui.text("The settings are open");
        }
    })
}

#[test]
fn a_window_opens_and_changes_what_another_one_shows() -> Result<(), TestError> {
    let mut app = player();
    assert!(app.windows().is_empty());
    assert!(app.switch_to("Player settings").is_err());
    app.click("Settings")?;
    assert_eq!(app.windows(), ["Player settings"]);
    assert!(app.has("The settings are open"));
    assert!(!app.has("Loud music"), "that is in the other window");

    app.switch_to("Player settings")?;
    app.click("Loud music")?;
    assert!(!app.has("Quiet") && !app.has("Loud"));
    app.switch_to_main();
    assert!(app.has("Loud"));
    Ok(())
}

#[test]
fn a_window_closes_from_inside_and_from_outside() -> Result<(), TestError> {
    let mut app = player();
    for closes_itself in [true, false] {
        app.click("Settings")?;
        app.switch_to("Player settings")?;
        if closes_itself {
            app.click("Done")?;
        } else {
            app.close();
        }
        // The test goes on with the window that is left.
        assert!(app.windows().is_empty());
        assert!(app.has("Settings") && !app.has("The settings are open"));
        assert!(!app.asks().close, "the app itself goes on");
    }
    Ok(())
}

#[test]
fn a_question_can_come_before_a_window_closes() -> Result<(), TestError> {
    let (mut open, mut asking) = (true, false);
    let mut app = Tester::new(move |ui| {
        ui.window("Letter", &mut open, |ui| {
            asking |= ui.close_asked();
            ui.dialog("Throw it away?", &mut asking, |ui| {
                if ui.button("Throw away").clicked() {
                    ui.close_window();
                }
            });
        });
    });
    app.switch_to("Letter")?;
    app.close();
    assert_eq!(app.windows(), ["Letter"]);
    app.click("Throw away")?;
    assert!(app.windows().is_empty());
    Ok(())
}

#[test]
fn every_window_of_a_list_keeps_what_is_its_own() -> Result<(), TestError> {
    let mut notes = vec![("Milk", String::new()), ("Call", String::new())];
    let mut app = Tester::new(move |ui| {
        if ui.button("Drop the first").clicked() {
            notes.remove(0);
        }
        for (title, words) in &mut notes {
            ui.key(*title);
            ui.window(*title, &mut true, |ui| {
                ui.text_field("Words", words);
            });
        }
    });
    assert_eq!(app.windows(), ["Milk", "Call"]);
    app.switch_to("Call")?;
    app.key(Key::Tab);
    app.type_text("the dent");
    app.switch_to("Milk")?;
    app.type_text("nobody hears this, as nothing has the keyboard here");
    app.switch_to_main();
    app.click("Drop the first")?;
    assert_eq!(app.windows(), ["Call"]);
    app.switch_to("Call")?;
    // The caret is still where it was.
    app.type_text("ist");
    assert_eq!(app.text("Words")?, "the dentist");
    Ok(())
}

#[test]
fn a_shortcut_only_counts_in_the_window_that_asks_for_it() -> Result<(), TestError> {
    let presses = Rc::new(Cell::new((0, 0)));
    let seen = presses.clone();
    let mut app = Tester::new(move |ui| {
        let (mut main, mut other) = presses.get();
        main += u32::from(ui.shortcut("Ctrl+S"));
        ui.window("Other", &mut true, |ui| {
            other += u32::from(ui.shortcut("Ctrl+S"));
        });
        presses.set((main, other));
    });
    app.shortcut("Ctrl+S");
    assert_eq!(seen.get(), (1, 0));
    app.switch_to("Other")?;
    app.shortcut("Ctrl+S");
    app.shortcut("Ctrl+S");
    assert_eq!(seen.get(), (1, 2));
    Ok(())
}

#[test]
fn a_window_has_the_size_the_app_says() -> Result<(), TestError> {
    let mut app = Tester::new(|ui| {
        let small = Window::new("Small")
            .size(300.0, f32::NAN)
            .min_size(0.0, 9.0);
        ui.window(small, &mut true, |ui| {
            let size = ui.window_size();
            ui.margin(0.0);
            ui.text(format!("{} by {}", size.width, size.height));
        });
        let size = ui.window_size();
        ui.text(format!("{} by {}", size.width, size.height));
    });
    assert!(app.has("720 by 480"));
    app.switch_to("Small")?;
    assert!(app.has("300 by 1"), "a size that is no number is the least");
    let picture = app.screenshot()?;
    assert_eq!((picture.width, picture.height), (300, 1));
    Ok(())
}

#[test]
fn nothing_is_drawn_behind_what_a_see_through_window_shows() -> Result<(), TestError> {
    const RED: Color = kroma::rgb(0xff0000);
    let mut app = Tester::new(|ui| {
        let layer = Window::new("Layer").size(100.0, 100.0).transparent(true);
        ui.window(layer, &mut true, |ui| {
            ui.margin(0.0);
            ui.custom(Role::Image, "Half").size(50.0, 100.0).draw(
                |paint: &mut Painter, state: &State| {
                    paint.rect(state.area, RED.alpha(0.5));
                },
            );
        });
    });
    app.switch_to("Layer")?;
    let picture = app.screenshot()?;
    assert_eq!(picture.pixel(80, 50), Some([0; 4]));
    let [red, green, blue, opacity] = picture.pixel(20, 50).unwrap_or_default();
    assert_eq!([red, green, blue], [255, 0, 0]);
    assert!((127..=128).contains(&opacity), "{opacity}");
    Ok(())
}

#[test]
fn a_window_asks_for_itself() -> Result<(), TestError> {
    let mut app = Tester::new(|ui| {
        ui.window("Tool", &mut true, |ui| {
            if ui.button("Pin").clicked() {
                ui.set_on_top(true);
                ui.set_click_through_gaps(true);
                ui.set_window_size(200.0, 100.0);
                ui.focus_window();
            }
            if ui.button("Hide").clicked() {
                ui.set_window_visible(false);
            }
        });
    });
    app.switch_to("Tool")?;
    app.click("Pin")?;
    app.switch_to_main();
    assert_eq!(app.asks().on_top, None);
    app.switch_to("Tool")?;
    let asks = app.asks();
    assert_eq!((asks.on_top, asks.focus), (Some(true), true));
    assert_eq!(asks.size, Some(kroma::Size::new(200.0, 100.0)));
    assert_eq!(asks.catches, Some(kroma::testing::Catches::Contents));
    app.click("Hide")?;
    assert_eq!(app.asks().visible, Some(false));
    Ok(())
}

#[test]
fn a_slider_in_one_window_ignores_the_mouse_in_another() -> Result<(), TestError> {
    let mut volume = 0.0;
    let mut app = Tester::new(move |ui| {
        ui.window("Mixer", &mut true, |ui| {
            ui.slider("Volume", &mut volume, 0.0..=1.0);
        });
        ui.text(if volume > 0.1 { "Loud" } else { "Quiet" });
    });
    let mouse = Pointer::Mouse;
    app.switch_to("Mixer")?;
    app.press("Volume")?;
    let from = app.area("Volume")?.center();
    let far = Point::new(from.x + 60.0, from.y);
    app.switch_to_main();
    app.send(&[Event::Moved(mouse, far), Event::Up(mouse)]);
    assert!(app.has("Quiet"));
    app.switch_to("Mixer")?;
    app.send(&[Event::Moved(mouse, far), Event::Up(mouse)]);
    app.switch_to_main();
    assert!(app.has("Loud"));
    Ok(())
}
