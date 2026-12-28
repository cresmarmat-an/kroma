//! The keyboard given to a control, held keys, the wheel and the middle mouse button.

use std::cell::Cell;
use std::rc::Rc;

use kroma::testing::{Event, Key, Pointer, TestError, Tester};
use kroma::{Modifiers, Painter, Point, Role, State, Ui};

fn nothing(_: &mut Painter, _: &State) {}

/// What an app put there last.
fn slot<T: Copy + 'static>(value: T) -> (Rc<Cell<T>>, Rc<Cell<T>>) {
    let slot = Rc::new(Cell::new(value));
    (slot.clone(), slot)
}

#[test]
fn an_app_gives_the_keyboard_to_a_field() -> Result<(), TestError> {
    let (inside, seen) = slot(false);
    let mut words = String::from("old words");
    let mut searching = false;
    let mut app = Tester::new(move |ui| {
        let opens = ui.shortcut("Ctrl+F");
        searching |= opens;
        ui.button("Another control");
        if searching {
            let mut field = ui.text_field("Search", &mut words);
            if opens {
                field.request_focus();
            }
            inside.set(field.focused());
        }
    });
    app.shortcut("Ctrl+F");
    assert!(seen.get(), "the code knows it in the same frame");
    app.type_text("new");
    assert_eq!(app.text("Search")?, "new", "what was there is replaced");
    // Asking again puts the user back in the field from anywhere.
    app.click("Another control")?;
    app.type_text("lost");
    app.shortcut("Ctrl+F");
    app.type_text("again");
    assert_eq!(app.text("Search")?, "again");
    Ok(())
}

#[test]
fn a_dialog_starts_where_the_app_says() -> Result<(), TestError> {
    let mut name = String::new();
    let mut open = false;
    let mut app = Tester::new(move |ui| {
        let opens = ui.button("Rename").clicked();
        open |= opens;
        ui.dialog("New name", &mut open, |ui| {
            ui.button("Cancel");
            let mut field = ui.text_field("Name", &mut name);
            if opens {
                field.request_focus();
            }
        });
    });
    app.click("Rename")?;
    app.type_text("Ana");
    assert_eq!(app.text("Name")?, "Ana");
    Ok(())
}

#[test]
fn what_cannot_have_the_keyboard_leaves_it_where_it_is() -> Result<(), TestError> {
    let mut words = String::new();
    let mut app = Tester::new(move |ui: &mut Ui| {
        ui.text_field("Words", &mut words);
        ui.text("Only text").request_focus();
        ui.button("Off").disabled(true).request_focus();
    });
    app.click("Words")?;
    app.type_text("abc");
    assert_eq!(app.text("Words")?, "abc");
    Ok(())
}

#[test]
fn a_click_knows_which_keys_were_held() -> Result<(), TestError> {
    let (held, seen) = slot(None);
    let mut app = Tester::new(move |ui| {
        if ui.button("Pick").clicked() {
            held.set(Some(ui.modifiers()));
        }
    });
    app.click("Pick")?;
    assert_eq!(seen.get(), Some(Modifiers::NONE));
    for modifiers in [Modifiers::COMMAND, Modifiers::SHIFT, Modifiers::ALT] {
        app.hold(modifiers);
        app.click("Pick")?;
        assert_eq!(seen.get(), Some(modifiers));
    }
    app.send(&[Event::Blurred]);
    app.click("Pick")?;
    assert_eq!(seen.get(), Some(Modifiers::NONE), "another window has them");
    Ok(())
}

#[test]
fn an_app_that_shows_held_keys_follows_them() {
    let mut app = Tester::new(|ui| {
        let words = if ui.modifiers().shift {
            "Large"
        } else {
            "Small"
        };
        ui.text(words);
    });
    assert!(app.has("Small"));
    app.hold(Modifiers::SHIFT);
    assert!(app.has("Large"));
    app.hold(Modifiers::NONE);
    assert!(app.has("Small"));
}

#[test]
fn the_wheel_and_the_middle_button_move_a_drawing_any_way() -> Result<(), TestError> {
    let (moved, seen) = slot(Point::default());
    let mut app = Tester::new(move |ui| {
        let mut map = ui.custom(Role::Image, "Map").size(200.0, 100.0).draggable();
        let (scrolled, dragged) = (map.scrolled_2d(), map.middle_dragged());
        map.draw(nothing);
        let now = moved.get();
        moved.set(Point::new(
            now.x + scrolled.x + dragged.x,
            now.y + scrolled.y + dragged.y,
        ));
    });
    app.scroll("Map", 30.0, 0.0)?;
    app.scroll("Map", 0.0, -5.0)?;
    assert_eq!(seen.take(), Point::new(30.0, -5.0));
    app.middle_drag("Map", 40.0, 25.0)?;
    assert_eq!(seen.take(), Point::new(40.0, 25.0));
    // Let go, so the mouse alone moves nothing.
    app.hover("Map")?;
    assert_eq!(seen.take(), Point::default());
    Ok(())
}

#[test]
fn a_middle_click_is_no_click_and_no_drag() -> Result<(), TestError> {
    let (counts, seen) = slot((0, 0));
    let mut app = Tester::new(move |ui| {
        let tab = ui.button("Tab");
        let (clicks, closes) = counts.get();
        counts.set((
            clicks + u32::from(tab.clicked()),
            closes + u32::from(tab.middle_clicked()),
        ));
    });
    app.hover("Tab")?;
    app.send(&[Event::MiddleDown, Event::MiddleUp]);
    assert_eq!(seen.get(), (0, 1));
    app.click("Tab")?;
    assert_eq!(seen.get(), (1, 1));
    app.middle_drag("Tab", 300.0, 200.0)?;
    app.hover("Tab")?;
    app.send(&[Event::MiddleDown]);
    app.send(&[Event::Left(Pointer::Mouse)]);
    app.send(&[Event::MiddleUp]);
    app.key(Key::Escape);
    assert_eq!(seen.get(), (1, 1));
    Ok(())
}
