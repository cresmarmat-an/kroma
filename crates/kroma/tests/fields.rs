//! Types into text fields the way a person does, through the public API only.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use kroma::testing::{TestError, Tester};
use kroma::{Painter, Point, State, Style};
use kroma_core::input::{Event, Held, Key, Pointer, Shortcut};

const FINGER: Pointer = Pointer::Finger(1);

/// A form that shows the name it was given, and what was sent with Enter.
fn form() -> Tester {
    let (mut name, mut password) = ("Ada".to_owned(), String::new());
    let mut sent = String::from("nothing");
    Tester::new(move |ui| {
        ui.heading(format!("Hello {name}"));
        if ui
            .text_field("Name", &mut name)
            .hint("Your name")
            .submitted()
        {
            sent = name.clone();
        }
        ui.password_field("Password", &mut password);
        ui.text(format!("Sent {sent}"));
        ui.button("Done");
    })
}

fn key(key: Key, held: Held) -> Event {
    Event::Key {
        key,
        down: true,
        held,
    }
}

const SHIFT: Held = Held {
    shift: true,
    word: false,
};
const WORD: Held = Held {
    shift: false,
    word: true,
};

/// Clicks a field at a distance from its left edge, `times` in a row.
fn click_at(app: &mut Tester, label: &str, x: f32, times: u32) -> Result<(), TestError> {
    let area = app.area(label)?;
    app.send(&[Event::Moved(
        Pointer::Mouse,
        Point::new(area.x + x, area.center().y),
    )]);
    for count in 1..=times {
        let down = match count {
            1 => Event::Down(Pointer::Mouse),
            count => Event::DownAgain(Pointer::Mouse, count),
        };
        app.send(&[down, Event::Up(Pointer::Mouse)]);
    }
    Ok(())
}

#[test]
fn typed_text_shows_everywhere_in_the_same_frame() -> Result<(), TestError> {
    let mut app = form();
    app.type_text("nobody listens");
    assert_eq!(app.text("Name")?, "Ada");
    click_at(&mut app, "Name", 200.0, 1)?;
    app.type_text(" Lovelace");
    assert_eq!(app.text("Name")?, "Ada Lovelace");
    // The heading comes before the field, and still knows.
    assert!(app.has("Hello Ada Lovelace"));
    Ok(())
}

#[test]
fn enter_sends_and_tab_goes_on_with_everything_selected() -> Result<(), TestError> {
    let mut app = form();
    app.key(Key::Tab);
    app.type_text("Grace");
    assert_eq!(app.text("Name")?, "Grace");
    app.key(Key::Enter);
    assert!(app.has("Sent Grace"));
    app.key(Key::Tab);
    app.type_text("secret");
    assert_eq!(app.text("Password")?, "••••••");
    app.send(&[Event::Shortcut(Shortcut::SelectAll)]);
    assert_eq!(app.copy(), None);
    Ok(())
}

#[test]
fn the_mouse_and_the_keyboard_select_the_same_way() -> Result<(), TestError> {
    let mut app = form();
    click_at(&mut app, "Name", 20.0, 2)?;
    assert_eq!(app.copy().as_deref(), Some("Ada"));
    app.type_text("one two three");
    click_at(&mut app, "Name", 45.0, 2)?;
    assert_eq!(app.copy().as_deref(), Some("two"));
    click_at(&mut app, "Name", 45.0, 3)?;
    assert_eq!(app.copy().as_deref(), Some("one two three"));
    app.send(&[
        key(Key::End, Held::default()),
        key(Key::Left, WORD),
        key(Key::End, SHIFT),
    ]);
    assert_eq!(app.copy().as_deref(), Some("three"));
    // Dragging from the start past the end, and then a click with Shift held.
    let area = app.area("Name")?;
    let at = |x: f32| Event::Moved(Pointer::Mouse, Point::new(area.x + x, area.center().y));
    app.send(&[
        at(1.0),
        Event::Down(Pointer::Mouse),
        at(900.0),
        Event::Up(Pointer::Mouse),
    ]);
    assert_eq!(app.copy().as_deref(), Some("one two three"));
    app.send(&[key(Key::Home, Held::default()), Event::Held(SHIFT)]);
    click_at(&mut app, "Name", 200.0, 1)?;
    assert_eq!(app.copy().as_deref(), Some("one two three"));
    Ok(())
}

#[test]
fn cut_paste_and_undo_belong_to_the_field() -> Result<(), TestError> {
    let mut app = form();
    app.key(Key::Tab);
    app.send(&[Event::Shortcut(Shortcut::Cut)]);
    assert!(app.has("Hello "));
    app.send(&[Event::Pasted("Alan\nTuring".into())]);
    assert_eq!(app.text("Name")?, "Alan Turing");
    app.send(&[
        Event::Shortcut(Shortcut::Undo),
        Event::Shortcut(Shortcut::Undo),
    ]);
    assert_eq!(app.text("Name")?, "Ada");
    app.send(&[Event::Shortcut(Shortcut::Redo)]);
    assert_eq!(app.text("Name")?, "");
    Ok(())
}

#[test]
fn a_finger_that_scrolls_does_not_open_a_field() -> Result<(), TestError> {
    let mut texts = vec![String::new(); 20];
    let mut app = Tester::new(move |ui| {
        ui.scroll(|ui| {
            for (number, text) in texts.iter_mut().enumerate() {
                ui.text_field(format!("Field {number}"), text);
            }
        })
        .height(200.0);
    });
    let start = app.area("Field 2")?.center();
    let to = |y: f32| Event::Moved(FINGER, Point::new(start.x, start.y + y));
    app.send(&[
        to(0.0),
        Event::Down(FINGER),
        to(-30.0),
        to(-60.0),
        Event::Up(FINGER),
    ]);
    app.type_text("no");
    assert!(
        app.elements()
            .iter()
            .all(|element| element.text.as_deref() != Some("no"))
    );
    let start = app.area("Field 4")?.center();
    app.send(&[
        Event::Moved(FINGER, start),
        Event::Down(FINGER),
        Event::Up(FINGER),
    ]);
    app.type_text("yes");
    assert_eq!(app.text("Field 4")?, "yes");
    Ok(())
}

#[test]
fn a_screen_reader_can_fill_in_a_field() -> Result<(), TestError> {
    let mut app = form();
    let field = app
        .elements()
        .into_iter()
        .find(|element| &*element.label == "Name");
    let id = field.expect("the form has a name field").id;
    app.send(&[Event::SetText(id, "Edsger".into())]);
    assert!(app.has("Hello Edsger"));
    Ok(())
}

#[test]
fn a_long_text_moves_so_that_the_caret_shows() -> Result<(), TestError> {
    let mut text = String::new();
    let mut app = Tester::new(move |ui| {
        ui.text_field("Long", &mut text).width(120.0);
    });
    app.key(Key::Tab);
    app.type_text("a text that is far too long for this small field");
    // Clicking near the right edge lands close to the end, not where the text began.
    click_at(&mut app, "Long", 108.0, 1)?;
    app.type_text("!");
    assert!(
        app.text("Long")?.ends_with("field!"),
        "{}",
        app.text("Long")?
    );
    click_at(&mut app, "Long", 1.0, 1)?;
    app.type_text("|");
    let text = app.text("Long")?;
    assert!(
        !text.starts_with('|') && text.find('|') < text.find('!'),
        "{text}"
    );
    Ok(())
}

#[test]
fn a_disabled_field_takes_nothing() -> Result<(), TestError> {
    let mut text = String::from("fixed");
    let mut app = Tester::new(move |ui| {
        ui.text_field("Locked", &mut text).disabled(true);
        ui.button("Other");
    });
    click_at(&mut app, "Locked", 20.0, 1)?;
    app.type_text("no");
    app.key(Key::Tab);
    app.type_text("no");
    assert_eq!(app.text("Locked")?, "fixed");
    Ok(())
}

#[test]
fn a_field_can_look_like_anything() -> Result<(), TestError> {
    let seen = Rc::new(RefCell::new(String::new()));
    let drawn = seen.clone();
    let mut text = String::new();
    let mut app = Tester::new(move |ui| {
        let drawn = drawn.clone();
        ui.text_field("Search", &mut text)
            .hint("Find a file")
            .style(Style::new().padding(40.0, 6.0).font_size(20.0))
            .look(move |paint: &mut Painter, state: &State| {
                let field = state.field.expect("this is a text field");
                *drawn.borrow_mut() = format!("{}/{}", field.text(), field.hint());
                paint.field(state);
            });
    });
    assert_eq!(*seen.borrow(), "/Find a file");
    app.key(Key::Tab);
    app.type_text("main.rs");
    assert_eq!(*seen.borrow(), "main.rs/Find a file");
    // Clicks follow the padding and the font that the style asked for.
    click_at(&mut app, "Search", 41.0, 1)?;
    app.type_text("src/");
    assert_eq!(app.text("Search")?, "src/main.rs");
    Ok(())
}

#[test]
fn enter_reaches_what_stands_above_the_field() -> Result<(), TestError> {
    let (mut name, mut sent) = (String::new(), 0);
    let mut app = Tester::new(move |ui| {
        ui.heading(format!("Sent {sent} times"));
        if ui.text_field("Name", &mut name).submitted() {
            sent += 1;
        }
    });
    app.click("Name")?;
    app.key(Key::Enter);
    assert!(app.has("Sent 1 times"));
    Ok(())
}

#[test]
fn a_number_is_taken_in_once_it_makes_sense() -> Result<(), TestError> {
    let number = Rc::new(Cell::new(5.0));
    let shared = number.clone();
    let mut app = Tester::new(move |ui| {
        let mut width = shared.get();
        ui.number_field("Width", &mut width, 1.0..=100.0);
        shared.set(width);
        ui.button("Done");
    });
    app.key(Key::Tab);
    app.type_text("2");
    assert_eq!(number.get(), 2.0);
    app.type_text("5,");
    app.type_text("5");
    assert_eq!(
        (number.get(), app.text("Width")?),
        (25.5, "25,5".to_owned())
    );
    app.type_text("00000");
    app.type_text("x");
    assert_eq!(number.get(), 25.5);
    app.click("Done")?;
    assert_eq!(app.text("Width")?, "25.5");
    Ok(())
}

#[test]
fn a_link_opens_its_address() -> Result<(), TestError> {
    let mut app = Tester::new(|ui| {
        ui.link("The guide", "https://example.com/guide");
    });
    app.click("The guide")?;
    assert_eq!(
        app.asks().address.as_deref(),
        Some("https://example.com/guide")
    );
    Ok(())
}

#[test]
fn enter_sends_a_message_and_shift_breaks_its_line() -> Result<(), TestError> {
    let sent = Rc::new(RefCell::new(Vec::new()));
    let (keep, mut message) = (sent.clone(), String::new());
    let mut sends = true;
    let mut app = Tester::new(move |ui| {
        ui.checkbox("Enter sends", &mut sends);
        let field = ui.text_area("Message", &mut message).submit_on_enter(sends);
        if field.submitted() {
            keep.borrow_mut().push(std::mem::take(&mut message));
        }
    });
    let shift = Held {
        shift: true,
        ..Held::default()
    };
    app.click("Message")?;
    app.type_text("one");
    app.send(&[Event::Key {
        key: Key::Enter,
        down: true,
        held: shift,
    }]);
    app.type_text("two");
    app.key(Key::Enter);
    assert_eq!(sent.take(), ["one\ntwo"]);
    assert_eq!(app.text("Message")?, "");
    app.type_text("three");
    app.key(Key::Enter);
    assert_eq!(sent.take(), ["three"], "the next one starts empty");

    app.click("Enter sends")?;
    app.click("Message")?;
    app.type_text("four");
    app.key(Key::Enter);
    assert_eq!(app.text("Message")?, "four\n");
    assert!(sent.take().is_empty());
    Ok(())
}
