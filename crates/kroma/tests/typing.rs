//! Controls of the app's own that take in typing.

use std::cell::RefCell;
use std::rc::Rc;

use kroma::testing::{Event, Held, Key, Pointer, Shortcut, TestError, Tester};
use kroma::{Painter, Point, Role, Selection, State, Typing, Ui};

type Heard = Rc<RefCell<Vec<Typing>>>;

/// Adds a page that notes down everything that is typed into it.
fn page(ui: &mut Ui, label: &str, takes_tab: bool, heard: &Heard) {
    let mut page = ui.custom(Role::TextArea, label).size(200.0, 60.0);
    heard.borrow_mut().extend(page.typed());
    page.takes_tab(takes_tab)
        .draw(|_: &mut Painter, _: &State| {});
}

/// What a page heard since the last call.
fn take(heard: &Heard) -> Vec<Typing> {
    std::mem::take(&mut heard.borrow_mut())
}

fn text(letters: &str) -> Typing {
    Typing::Text(letters.into())
}

fn focused(test: &Tester, label: &str) -> bool {
    test.has(&format!("{label} has the keyboard"))
}

/// A page between two buttons, and what it hears.
fn between_buttons(takes_tab: bool) -> (Tester, Heard) {
    let heard = Heard::default();
    let own = heard.clone();
    let test = Tester::new(move |ui| {
        for label in ["Before", "Page", "After"] {
            if label == "Page" {
                page(ui, label, takes_tab, &own);
            } else if ui.button(label).focused() {
                ui.text(format!("{label} has the keyboard"));
            }
        }
    });
    (test, heard)
}

#[test]
fn a_control_hears_everything_that_is_typed_in_the_right_order() -> Result<(), TestError> {
    let (mut test, heard) = between_buttons(false);
    test.type_text("lost");
    assert_eq!(take(&heard), []);
    test.click("Page")?;
    test.type_text("hi");
    test.key(Key::Left);
    test.key(Key::Left);
    test.key(Key::Enter);
    let down = |shift, word| Event::Key {
        key: Key::Right,
        down: true,
        held: Held { shift, word },
    };
    test.send(&[
        down(true, true),
        Event::Pasted("two\nlines".into()),
        Event::Shortcut(Shortcut::Undo),
    ]);
    let quiet = Held::default();
    let both = Held {
        shift: true,
        word: true,
    };
    assert_eq!(
        take(&heard),
        [
            text("h"),
            text("i"),
            Typing::Key(Key::Left, quiet),
            Typing::Key(Key::Left, quiet),
            Typing::Key(Key::Enter, quiet),
            Typing::Key(Key::Right, both),
            Typing::Pasted("two\nlines".into()),
            Typing::Undo,
        ]
    );
    test.click("After")?;
    test.type_text("x");
    assert_eq!(take(&heard), []);
    Ok(())
}

#[test]
fn a_space_comes_once_and_as_a_letter() -> Result<(), TestError> {
    let (mut test, heard) = between_buttons(false);
    test.click("Page")?;
    let space = |down| Event::Key {
        key: Key::Space,
        down,
        held: Held::default(),
    };
    test.send(&[space(true), Event::Typed(" ".into()), space(false)]);
    assert_eq!(take(&heard), [text(" ")]);
    Ok(())
}

#[test]
fn tab_leads_on_unless_the_control_wants_it() -> Result<(), TestError> {
    let (mut test, heard) = between_buttons(false);
    test.click("Page")?;
    test.key(Key::Tab);
    assert!(focused(&test, "After"));
    assert_eq!(take(&heard), []);
    Ok(())
}

#[test]
fn escape_lets_tab_out_of_a_control_that_wants_it() -> Result<(), TestError> {
    let quiet = Held::default();
    let (mut test, heard) = between_buttons(true);
    test.key(Key::Tab);
    test.key(Key::Tab);
    test.key(Key::Tab);
    assert_eq!(take(&heard), [Typing::Key(Key::Tab, quiet)]);
    test.key(Key::Escape);
    // Whoever goes on writing wants the Tab key back.
    test.type_text("a");
    test.key(Key::Tab);
    assert_eq!(
        take(&heard),
        [
            Typing::Key(Key::Escape, quiet),
            text("a"),
            Typing::Key(Key::Tab, quiet),
        ]
    );
    test.key(Key::Escape);
    test.key(Key::Tab);
    assert!(focused(&test, "After"));
    assert_eq!(take(&heard), [Typing::Key(Key::Escape, quiet)]);

    let back = Event::Key {
        key: Key::Tab,
        down: true,
        held: Held {
            shift: true,
            word: false,
        },
    };
    test.click("Page")?;
    test.key(Key::Escape);
    test.send(&[back]);
    assert!(focused(&test, "Before"));
    Ok(())
}

#[test]
fn escape_lets_tab_out_even_if_the_app_uses_it_too() -> Result<(), TestError> {
    let heard = Heard::default();
    let own = heard.clone();
    let mut test = Tester::new(move |ui| {
        if ui.shortcut("Escape") {
            own.borrow_mut().push(text("the app's own Escape"));
        }
        page(ui, "Page", true, &own);
        if ui.button("After").focused() {
            ui.text("After has the keyboard");
        }
    });
    test.click("Page")?;
    test.shortcut("Escape");
    assert_eq!(take(&heard), [text("the app's own Escape")]);
    test.key(Key::Tab);
    assert!(focused(&test, "After"));
    Ok(())
}

#[test]
fn what_nobody_asks_for_is_not_kept() -> Result<(), TestError> {
    let heard = Heard::default();
    let own = heard.clone();
    let (mut shows, mut asks) = (true, true);
    let mut test = Tester::new(move |ui| {
        shows ^= ui.shortcut("F1");
        asks ^= ui.shortcut("F2");
        if shows && asks {
            page(ui, "Page", false, &own);
        } else if shows {
            let page = ui.custom(Role::TextArea, "Page").size(200.0, 60.0);
            page.draggable().draw(|_: &mut Painter, _: &State| {});
        }
    });
    test.click("Page")?;
    test.shortcut("F1");
    test.type_text("while it is gone");
    test.shortcut("F1");
    assert_eq!(take(&heard), []);
    test.click("Page")?;
    test.shortcut("F2");
    test.type_text("while it doesn't listen");
    test.shortcut("F2");
    assert_eq!(take(&heard), []);
    // It never lost the keyboard this time, so it hears again at once.
    test.type_text("x");
    assert_eq!(take(&heard), [text("x")]);
    Ok(())
}

#[test]
fn composing_ends_when_the_keyboard_goes_elsewhere() -> Result<(), TestError> {
    let (mut test, heard) = between_buttons(false);
    test.click("Page")?;
    let composing = |letters: &str, caret| Event::Composing(letters.into(), caret);
    test.send(&[composing("", None), composing("ni", Some(2))]);
    assert_eq!(take(&heard), [Typing::Composing("ni".into(), Some(2))]);
    test.click("After")?;
    assert_eq!(take(&heard), [Typing::Composing("".into(), None)]);
    test.click("Page")?;
    test.send(&[
        composing("ni", Some(2)),
        composing("", None),
        Event::Typed("你".into()),
    ]);
    assert_eq!(
        take(&heard),
        [
            Typing::Composing("ni".into(), Some(2)),
            Typing::Composing("".into(), None),
            text("你"),
        ]
    );
    Ok(())
}

#[test]
fn keys_of_the_text_stay_with_the_control_and_others_reach_the_app() -> Result<(), TestError> {
    let heard = Heard::default();
    let own = heard.clone();
    let mut test = Tester::new(move |ui| {
        for keys in ["Ctrl+A", "Ctrl+S", "B"] {
            if ui.shortcut(keys) {
                own.borrow_mut().push(text(keys));
            }
        }
        if ui.pasted_text().is_some() {
            own.borrow_mut().push(text("the app pasted"));
        }
        page(ui, "Page", false, &own);
    });
    test.shortcut("Ctrl+A");
    test.shortcut("B");
    test.send(&[Event::Pasted("x".into())]);
    assert_eq!(take(&heard), ["Ctrl+A", "B", "the app pasted"].map(text));
    test.click("Page")?;
    test.shortcut("Ctrl+A");
    test.shortcut("Ctrl+S");
    test.shortcut("B");
    test.send(&[Event::Pasted("x".into())]);
    assert_eq!(
        take(&heard),
        [
            Typing::SelectAll,
            text("Ctrl+S"),
            Typing::Pasted("x".into())
        ]
    );
    Ok(())
}

#[test]
fn a_finger_that_scrolls_over_a_control_doesn_t_open_the_keyboard() -> Result<(), TestError> {
    let (mut test, heard) = between_buttons(false);
    let finger = Pointer::Finger(1);
    let at = test.area("Page")?.center();
    let below = Point::new(at.x, at.y + 20.0);
    test.send(&[
        Event::Moved(finger, at),
        Event::Down(finger),
        Event::Moved(finger, below),
        Event::Up(finger),
        Event::Typed("a".into()),
    ]);
    assert_eq!(take(&heard), []);
    test.send(&[
        Event::Moved(finger, at),
        Event::Down(finger),
        Event::Up(finger),
        Event::Typed("b".into()),
    ]);
    assert_eq!(take(&heard), [text("b")]);
    Ok(())
}

#[test]
fn a_screen_reader_hears_the_text_and_moves_the_caret() -> Result<(), TestError> {
    let heard = Heard::default();
    let own = heard.clone();
    let mut test = Tester::new(move |ui| {
        let mut page = ui.custom(Role::TextArea, "Page").size(200.0, 60.0);
        own.borrow_mut().extend(page.typed());
        // The end is past the text, as after an edit that the app forgot to count.
        page.written("one\ntwo", 4..99)
            .draw(|_: &mut Painter, _: &State| {});
    });
    let page = test
        .elements()
        .into_iter()
        .find(|element| &*element.label == "Page")
        .ok_or_else(|| TestError::NotFound("Page".to_owned()))?;
    assert_eq!(page.text.as_deref(), Some("one\ntwo"));
    assert_eq!(page.selection, Some(Selection::from(4..7)));
    test.send(&[
        Event::Select(page.id, Selection::at(1)),
        Event::SetText(page.id, "three".into()),
    ]);
    assert_eq!(
        take(&heard),
        [
            Typing::Select(Selection::at(1)),
            Typing::SelectAll,
            Typing::Pasted("three".into()),
        ]
    );
    Ok(())
}

#[test]
fn a_screen_reader_moves_the_caret_of_a_text_field_too() -> Result<(), TestError> {
    let mut words = "one two".to_owned();
    let mut test = Tester::new(move |ui| {
        ui.text_area("Words", &mut words);
    });
    let find = |test: &Tester| {
        let mut elements = test.elements().into_iter();
        elements.find(|element| &*element.label == "Words")
    };
    let field = find(&test).ok_or_else(|| TestError::NotFound("Words".to_owned()))?;
    test.click("Words")?;
    let backwards = Selection {
        anchor: 7,
        caret: 4,
    };
    test.send(&[Event::Select(field.id, backwards)]);
    assert_eq!(
        find(&test).and_then(|field| field.selection),
        Some(backwards)
    );
    test.type_text("2");
    assert_eq!(test.text("Words")?, "one 2");
    Ok(())
}
