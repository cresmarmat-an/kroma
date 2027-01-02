//! What an editor for code needs from a text area: indenting, undoing, places and long lines.

use std::cell::RefCell;
use std::rc::Rc;

use kroma::testing::{TestError, Tester};
use kroma::{Key, Modifiers, Point, Response, Selection, Style, Ui};

/// What the code around the text area saw, and what it should do next.
#[derive(Default)]
struct Shared {
    text: String,
    selection: Option<Selection>,
    scrolled: Point,
    select: Option<Selection>,
    scroll_to: Option<Point>,
    replace: Option<String>,
}

type Desk = Rc<RefCell<Shared>>;

/// A text area with everything for code, between two buttons.
fn editor(
    text: &str,
    set: impl for<'a, 'b> Fn(Response<'a, 'b>) -> Response<'a, 'b> + 'static,
) -> (Tester, Desk) {
    let desk = Desk::default();
    desk.borrow_mut().text = text.to_owned();
    let shared = desk.clone();
    let app = Tester::new(move |ui: &mut Ui| {
        let desk = &mut *shared.borrow_mut();
        ui.button("Before");
        let acts = ui.button("Act").clicked();
        if let Some(text) = desk.replace.take_if(|_| acts) {
            desk.text = text;
        }
        let area = ui.text_area("Code", &mut desk.text);
        let mut area = set(area.width(300.0).height(120.0));
        if acts {
            if let Some(selection) = desk.select.take() {
                area.select(selection);
                area.request_focus();
            }
            if let Some(place) = desk.scroll_to.take() {
                area.scroll_to(place);
            }
        }
        desk.selection = area.selection();
        desk.scrolled = area.scroll_position();
        ui.button("After");
    });
    (app.calm(), desk)
}

fn select(app: &mut Tester, desk: &Desk, selection: Selection) -> Result<(), TestError> {
    desk.borrow_mut().select = Some(selection);
    app.click("Act")
}

fn press_tab(app: &mut Tester, modifiers: Modifiers) {
    app.hold(modifiers);
    app.key(Key::Tab);
    app.hold(Modifiers::NONE);
}

#[test]
fn tab_indents_and_escape_lets_it_lead_on() -> Result<(), TestError> {
    let (mut app, desk) = editor("one\ntwo\n\nthree", |area| area.takes_tab(true));
    select(&mut app, &desk, Selection::at(2))?;
    app.key(Key::Tab);
    assert_eq!(desk.borrow().text, "on  e\ntwo\n\nthree");
    app.shortcut("Ctrl+Z");
    assert_eq!(desk.borrow().text, "one\ntwo\n\nthree");

    let both = Selection {
        anchor: 1,
        caret: 11,
    };
    select(&mut app, &desk, both)?;
    press_tab(&mut app, Modifiers::NONE);
    assert_eq!(desk.borrow().text, "    one\n    two\n\n    three");
    assert_eq!(desk.borrow().selection.map(Selection::range), Some(5..23));
    press_tab(&mut app, Modifiers::SHIFT);
    assert_eq!(desk.borrow().text, "one\ntwo\n\nthree");
    assert_eq!(desk.borrow().selection, Some(both));
    press_tab(&mut app, Modifiers::SHIFT);
    assert_eq!(desk.borrow().text, "one\ntwo\n\nthree");

    app.key(Key::Escape);
    app.key(Key::Tab);
    app.type_text("x");
    assert_eq!(
        desk.borrow().text,
        "one\ntwo\n\nthree",
        "After has the keyboard"
    );
    Ok(())
}

#[test]
fn tab_still_leads_on_where_nobody_asked_or_nothing_can_change() -> Result<(), TestError> {
    for read_only in [false, true] {
        let (mut app, desk) = editor("ab", move |area| {
            area.takes_tab(read_only).read_only(read_only)
        });
        select(&mut app, &desk, Selection::at(2))?;
        app.key(Key::Tab);
        app.type_text("x");
        assert_eq!(desk.borrow().text, "ab");
    }
    Ok(())
}

#[test]
fn a_change_by_the_app_is_undone_with_what_led_to_it() {
    let mut code = String::new();
    let text = Rc::new(RefCell::new(String::new()));
    let seen = text.clone();
    let mut app = Tester::new(move |ui| {
        let field = ui.text_area("Code", &mut code).undoable(true);
        let caret = field.selection().map_or(0, |selection| selection.caret);
        let (before, after) = code.split_at(caret);
        if field.changed() && before.ends_with('(') && !after.starts_with(')') {
            code.insert(caret, ')');
        }
        seen.borrow_mut().clone_from(&code);
    });
    app.click("Code").expect("it is there");
    app.type_text("abc ");
    app.type_text("(");
    assert_eq!(*text.borrow(), "abc ()");
    app.type_text("x");
    assert_eq!(
        *text.borrow(),
        "abc (x)",
        "the caret stays before the bracket"
    );
    app.shortcut("Ctrl+Z");
    assert_eq!(*text.borrow(), "abc ()");
    app.shortcut("Ctrl+Z");
    assert_eq!(*text.borrow(), "abc ");
    app.shortcut("Ctrl+Shift+Z");
    assert_eq!(*text.borrow(), "abc ()");
}

#[test]
fn a_change_by_the_app_alone_is_a_step_of_its_own() -> Result<(), TestError> {
    for undoable in [true, false] {
        let (mut app, desk) = editor("{a:1}", move |area| area.undoable(undoable));
        select(&mut app, &desk, Selection::at(4))?;
        app.type_text("2");
        desk.borrow_mut().replace = Some("{ \"a\": 12 }".to_owned());
        app.click("Act")?;
        app.click("Code")?;
        app.shortcut("Ctrl+Z");
        let expected = if undoable { "{a:12}" } else { "{ \"a\": 12 }" };
        assert_eq!(desk.borrow().text, expected);
        app.shortcut("Ctrl+Z");
        let expected = if undoable { "{a:1}" } else { "{ \"a\": 12 }" };
        assert_eq!(desk.borrow().text, expected);
    }
    Ok(())
}

#[test]
fn selecting_shows_the_place_and_typing_goes_there() -> Result<(), TestError> {
    let lines: String = (1..=200).map(|line| format!("line {line}\n")).collect();
    let (mut app, desk) = editor(&lines, |area| area.line_numbers(true));
    let at = lines.find("line 150").expect("it is there");
    let word = Selection {
        anchor: at,
        caret: at + 8,
    };
    select(&mut app, &desk, word)?;
    app.type_text("here");
    assert!(desk.borrow().text.contains("line 149\nhere\nline 151"));
    app.key(Key::Right);
    let caret = desk.borrow().selection;
    assert_eq!(caret, Some(Selection::at(at + 5)));
    let scrolled = desk.borrow().scrolled;
    assert!(scrolled.y > 1000.0, "{scrolled:?}");

    // A place comes back just as it was, even if the caret isn't there.
    desk.borrow_mut().scroll_to = Some(Point::new(0.0, 500.0));
    app.click("Act")?;
    app.click("Before")?;
    assert_eq!(desk.borrow().scrolled, Point::new(0.0, 500.0));
    // Past the end means the end, and a place inside a letter means before it.
    select(&mut app, &desk, Selection::at(usize::MAX))?;
    let length = desk.borrow().text.len();
    assert_eq!(desk.borrow().selection, Some(Selection::at(length)));
    Ok(())
}

#[test]
fn a_new_text_and_a_place_in_it_can_come_together() -> Result<(), TestError> {
    let (mut app, desk) = editor("short", |area| area);
    desk.borrow_mut().replace = Some("a much longer text".to_owned());
    select(&mut app, &desk, Selection::at(13))?;
    assert_eq!(desk.borrow().selection, Some(Selection::at(13)));
    Ok(())
}

#[test]
fn long_lines_scroll_across_instead_of_going_on_below() -> Result<(), TestError> {
    let long = "word ".repeat(100);
    let (mut app, desk) = editor(&format!("{long}\nshort"), |area| area.wrap(false));
    select(&mut app, &desk, Selection::at(long.len()))?;
    app.click("Before")?;
    let there = desk.borrow().scrolled;
    assert!(there.x > 1000.0 && there.y == 0.0, "{there:?}");

    // Down goes to the short line, and the text scrolls back with the caret.
    select(&mut app, &desk, Selection::at(long.len()))?;
    app.key(Key::Down);
    app.type_text("!");
    assert!(desk.borrow().text.ends_with("\nshort!"));
    app.click("Before")?;
    assert!(desk.borrow().scrolled.x < 20.0);

    app.scroll("Code", 200.0, 0.0)?;
    app.click("Before")?;
    assert_eq!(desk.borrow().scrolled, Point::new(200.0, 0.0));
    // A click lands on the letter that shows there now, and not on the one that did before.
    app.click("Code")?;
    app.click("Before")?;
    let caret = desk
        .borrow()
        .selection
        .map_or(0, |selection| selection.caret);
    assert!(caret > 30, "{caret}");
    Ok(())
}

#[test]
fn numbers_make_room_for_themselves_and_show() -> Result<(), TestError> {
    let paper = |numbers: bool| -> Result<_, TestError> {
        let mut text = "\n\n\n".to_owned();
        let mut app = Tester::new(move |ui| {
            ui.margin(0.0);
            ui.text_area("Code", &mut text)
                .width(200.0)
                .height(100.0)
                .line_numbers(numbers);
        })
        .window(200.0, 100.0, 1.0);
        app.screenshot()
    };
    let inked = |picture: &kroma::testing::Screenshot| {
        let paper = picture.pixel(190, 50);
        let all = (4..90).flat_map(|y| (4..190).map(move |x| (x, y)));
        all.filter(|&(x, y)| picture.pixel(x, y) != paper).count()
    };
    assert_eq!(inked(&paper(false)?), 0);
    assert!(inked(&paper(true)?) > 40);
    Ok(())
}

#[test]
fn no_line_shows_between_two_selected_rows() -> Result<(), TestError> {
    let text = "        deep\n".repeat(5);
    for size in [13.0, 14.0, 15.3] {
        let style = Style::new().font_size(size);
        let (mut app, desk) = editor(&text, move |area| area.style(style.clone()));
        select(&mut app, &desk, Selection::from(0..text.len()))?;
        let area = app.area("Code")?;
        let picture = app.screenshot()?;
        // This column runs through the spaces before the words.
        let x = (area.x + 20.0) as u32;
        let rows = (area.y as u32 + 14)..(area.y as u32 + 60);
        let column: Vec<_> = rows.filter_map(|y| picture.pixel(x, y)).collect();
        assert!(column.iter().all(|pixel| *pixel == column[0]), "{size}");
    }
    Ok(())
}
