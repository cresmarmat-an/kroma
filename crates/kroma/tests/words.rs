//! Text with several looks, text that can be selected, and colors in a text field.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use kroma::testing::{Event, Key, Pointer, Shortcut, TestError, Tester};
use kroma::{BLACK, Color, Point, Role, Span, Style, WHITE, rgb};

const RED: Color = rgb(0xFF0000);
const GREEN: Color = rgb(0x00A000);

/// How many pixels of a picture have about this color.
fn count(app: &mut Tester, color: Color) -> Result<usize, TestError> {
    let shot = app.screenshot()?;
    let wanted = [color.red, color.green, color.blue].map(|part| (part * 255.0) as i32);
    let (pixels, _) = shot.pixels.as_chunks::<4>();
    let is_close = |pixel: &&[u8; 4]| {
        let mut parts = pixel.iter().zip(wanted);
        parts.all(|(&is, wanted)| (i32::from(is) - wanted).abs() < 40)
    };
    Ok(pixels.iter().filter(is_close).count())
}

/// Drags the mouse from one point to another.
fn sweep(app: &mut Tester, from: Point, to: Point) {
    app.send(&[
        Event::Moved(Pointer::Mouse, from),
        Event::Down(Pointer::Mouse),
        Event::Moved(Pointer::Mouse, to),
        Event::Up(Pointer::Mouse),
    ]);
}

#[test]
fn parts_of_a_text_look_different_and_wrap_together() -> Result<(), TestError> {
    let mut app = Tester::new(|ui| {
        ui.rich_text([
            Span::new("plain and "),
            Span::new("red letters").color(RED),
            Span::new(" and "),
            Span::new("code").fill(GREEN),
            Span::new(" and a few more words, so it needs a second line"),
        ])
        .width(260.0);
        ui.text("plain and red letters and code and a few more words, so it needs a second line")
            .width(260.0);
    });
    assert!(count(&mut app, RED)? > 20);
    assert!(count(&mut app, GREEN)? > 200);
    let all = "plain and red letters and code and a few more words, so it needs a second line";
    let same: Vec<_> = app
        .elements()
        .into_iter()
        .filter(|element| &*element.label == all)
        .collect();
    assert_eq!(same.len(), 2, "a screen reader gets the whole text");
    assert_eq!(same[0].area.height, same[1].area.height);
    Ok(())
}

#[test]
fn a_larger_part_makes_its_line_higher() -> Result<(), TestError> {
    let mut app = Tester::new(|ui| {
        ui.rich_text(["one\n", "two\n", "three"]);
        ui.rich_text([
            Span::new("one, "),
            Span::new("large\n\n").font_size(30.0),
            Span::new("three, "),
            Span::new("bold").font_weight(700.0).italic(),
        ]);
        ui.text("one, two\nthree\nfour");
    });
    let height = |app: &Tester, label: &str| app.area(label).map(|area| area.height);
    let plain = height(&app, "one, two\nthree\nfour")?;
    assert_eq!(height(&app, "one\ntwo\nthree")?, plain);
    // One large line, an empty one that is as large, and a small one.
    let (small, large) = (plain / 3.0, 30.0 * 1.4);
    let found = height(&app, "one, large\n\nthree, bold")?;
    assert!((found - large * 2.0 - small).abs() < 3.0, "{found}");
    app.screenshot()?;
    Ok(())
}

#[test]
fn links_among_other_words_take_clicks_and_the_keyboard() -> Result<(), TestError> {
    let clicks = Rc::new(RefCell::new(Vec::new()));
    let log = clicks.clone();
    let mut app = Tester::new(move |ui| {
        let text = ui.rich_text([
            Span::new("Ask "),
            Span::new("Maya").clickable(),
            Span::new(" or read "),
            Span::new("the long page about all of it").link("https://example.com/page"),
            Span::new(", or both."),
        ]);
        log.borrow_mut().extend(text.width(180.0).clicked_span());
    });
    let maya = app.area("Maya")?;
    assert!(maya.width > 20.0 && maya.width < 60.0);
    app.click("Maya")?;
    assert_eq!(*clicks.borrow(), [1]);
    // The words before a link are not a part of it.
    let beside = Point::new(maya.x - 6.0, maya.y + 5.0);
    app.send(&[Event::Moved(Pointer::Mouse, beside)]);
    app.send(&[Event::Down(Pointer::Mouse), Event::Up(Pointer::Mouse)]);
    assert_eq!(*clicks.borrow(), [1]);

    let page = "the long page about all of it";
    let area = app.area(page)?;
    assert!(
        area.height > maya.height * 1.5,
        "it goes on in the next line"
    );
    // The corner of its area is left of where the link starts, so it isn't on the link.
    app.send(&[Event::Moved(
        Pointer::Mouse,
        Point::new(area.x + 2.0, area.y + 3.0),
    )]);
    app.send(&[Event::Down(Pointer::Mouse), Event::Up(Pointer::Mouse)]);
    assert_eq!(app.asks().address, None);
    app.key(Key::Tab);
    app.key(Key::Tab);
    app.key(Key::Enter);
    assert_eq!(
        app.asks().address.as_deref(),
        Some("https://example.com/page")
    );
    assert_eq!(*clicks.borrow(), [1, 3]);
    let links = app.elements().into_iter();
    assert_eq!(links.filter(|node| node.role == Role::Link).count(), 2);
    Ok(())
}

#[test]
fn a_disabled_text_has_no_links() -> Result<(), TestError> {
    let mut app = Tester::new(|ui| {
        let text = ui.rich_text([Span::new("off").clickable()]);
        let clicked = text.disabled(true).clicked_span();
        assert_eq!(clicked, None);
    });
    app.click("off")?;
    app.key(Key::Tab);
    app.key(Key::Enter);
    Ok(())
}

#[test]
fn words_can_be_selected_and_copied() -> Result<(), TestError> {
    let mut app = Tester::new(|ui| {
        ui.text("first line\nsecond line").selectable(true);
        ui.text("fixed");
        ui.button("B");
    });
    let area = app.area("first line\nsecond line")?;
    let (left, right) = (area.x, area.x + area.width);
    let (top, bottom) = (area.y + 4.0, area.y + area.height - 4.0);
    sweep(
        &mut app,
        Point::new(left, top),
        Point::new(right + 50.0, bottom),
    );
    assert_eq!(app.copy().as_deref(), Some("first line\nsecond line"));
    // Two clicks take a word, and Shift with an arrow key changes how much is selected.
    app.send(&[Event::Moved(Pointer::Mouse, Point::new(left + 5.0, bottom))]);
    app.send(&[Event::Down(Pointer::Mouse), Event::Up(Pointer::Mouse)]);
    app.send(&[
        Event::DownAgain(Pointer::Mouse, 2),
        Event::Up(Pointer::Mouse),
    ]);
    assert_eq!(app.copy().as_deref(), Some("second"));
    app.send(&[Event::Shortcut(Shortcut::SelectAll)]);
    assert_eq!(app.copy().as_deref(), Some("first line\nsecond line"));
    // Nothing changes it.
    app.type_text("x");
    app.key(Key::Backspace);
    app.send(&[Event::Pasted("y".into()), Event::Shortcut(Shortcut::Cut)]);
    assert!(app.has("first line\nsecond line"));
    let cut = app.copy();
    assert_eq!(cut.as_deref(), Some("first line\nsecond line"));
    // Once the user does something else, nothing is selected any more.
    app.click("B")?;
    assert_eq!(app.copy(), None);
    // Other text can't be selected, and Tab only goes to what does something.
    let fixed = app.area("fixed")?.center();
    sweep(
        &mut app,
        Point::new(left, fixed.y),
        Point::new(right, fixed.y),
    );
    assert_eq!(app.copy(), None);
    Ok(())
}

#[test]
fn a_selection_shows_and_leaves_the_layout_alone() -> Result<(), TestError> {
    let app = |selectable: bool| {
        Tester::new(move |ui| {
            ui.text("Some words that go on in the next line")
                .selectable(selectable)
                .width(150.0);
            ui.text("below");
        })
    };
    let (mut with, mut without) = (app(true), app(false));
    assert_eq!(with.area("below")?, without.area("below")?);
    let before = with.screenshot()?;
    assert_eq!(before.pixels, without.screenshot()?.pixels);
    let area = with.area("Some words that go on in the next line")?;
    let from = Point::new(area.x + 1.0, area.y + 5.0);
    sweep(&mut with, from, Point::new(area.x + 60.0, area.y + 5.0));
    assert_ne!(before.pixels, with.screenshot()?.pixels);
    with.send(&[Event::Blurred]);
    with.wait(Duration::from_secs(1));
    assert_eq!(before.pixels, with.screenshot()?.pixels);
    Ok(())
}

#[test]
fn text_with_several_looks_can_be_selected_too() -> Result<(), TestError> {
    let mut app = Tester::new(|ui| {
        ui.rich_text([
            Span::new("Big ").font_size(30.0),
            Span::new("small "),
            Span::new("link").clickable(),
        ])
        .selectable(true);
    });
    let area = app.area("Big small link")?;
    let end = app.area("link")?.x - 1.0;
    let y = area.y + area.height / 2.0;
    sweep(&mut app, Point::new(area.x, y), Point::new(end, y));
    assert_eq!(app.copy().as_deref(), Some("Big small "));
    Ok(())
}

#[test]
fn a_read_only_field_can_be_copied_and_not_changed() -> Result<(), TestError> {
    let mut log = "one\ntwo\nthree".to_owned();
    let mut pasted = 0;
    let mut app = Tester::new(move |ui| {
        let field = ui.text_area("Log", &mut log).read_only(true);
        assert!(!field.changed());
        pasted += usize::from(ui.pasted_text().is_some());
        ui.text(format!("pasted {pasted}"));
    });
    app.click("Log")?;
    app.type_text("x");
    app.key(Key::Enter);
    app.send(&[Event::Pasted("y".into()), Event::Shortcut(Shortcut::Undo)]);
    assert_eq!(app.text("Log")?, "one\ntwo\nthree");
    assert!(app.has("pasted 1"), "the field has no use for it");
    app.send(&[
        Event::Shortcut(Shortcut::SelectAll),
        Event::Shortcut(Shortcut::Cut),
    ]);
    assert_eq!(app.copy().as_deref(), Some("one\ntwo\nthree"));
    assert_eq!(app.text("Log")?, "one\ntwo\nthree");
    Ok(())
}

#[test]
fn only_the_lines_that_show_are_asked_for_their_colors() -> Result<(), TestError> {
    let asked = Rc::new(RefCell::new(Vec::new()));
    let log = asked.clone();
    let mut code: String = (0..5000)
        .map(|line| format!("let a{line} = 1; // note\n"))
        .collect();
    let mut app = Tester::new(move |ui| {
        let log = log.clone();
        ui.text_area("Code", &mut code)
            .style(Style::new().fill(WHITE).text(BLACK))
            .highlight(move |number, line| {
                assert!(line.starts_with(&format!("let a{number}")) || line.is_empty());
                log.borrow_mut().push(number);
                line.find("//")
                    .map(|start| (start..line.len(), RED))
                    .into_iter()
                    .collect()
            });
    });
    assert!(count(&mut app, RED)? > 30);
    assert!(asked.borrow().iter().all(|&number| number < 20));
    asked.borrow_mut().clear();
    app.scroll("Code", 0.0, 50_000.0)?;
    app.wait(Duration::from_secs(2));
    assert!(count(&mut app, RED)? > 30);
    let most = asked.borrow().iter().copied().max();
    assert!(most.is_some_and(|number| number > 1000), "{most:?}");
    Ok(())
}

#[test]
fn text_can_be_measured_before_anything_is_drawn() -> Result<(), TestError> {
    let (send, measured) = mpsc::channel();
    let mut app = Tester::new(move |ui| {
        ui.margin(0.0);
        let style = Style::new().font_size(20.0);
        let words = ui.measure("Wide and narrow", &style);
        let lines = ui.measure_wrapped("Wide and narrow", &style, 100.0);
        send.send((words, lines)).expect("the test listens");
        ui.text("Wide and narrow").style(style).one_line();
    });
    app.wait(Duration::ZERO);
    let (words, lines) = measured.recv().expect("the code has run");
    let shown = app.area("Wide and narrow")?;
    assert!((words.size().width - shown.width).abs() <= 1.0);
    assert!((words.size().height - shown.height).abs() <= 1.0);

    // From a letter to its place, and back.
    let caret = words.caret(5);
    assert!(caret.x > words.caret(4).x && caret.x < words.size().width);
    assert_eq!(words.index_at((caret.x + 1.0, caret.y + 2.0)), 5);
    assert_eq!(words.index_at((-10.0, 0.0)), 0);
    assert_eq!(words.index_at((9999.0, 0.0)), "Wide and narrow".len());

    assert!(lines.size().width <= 100.0);
    assert!(lines.size().height > words.size().height * 1.5);
    assert_eq!(lines.areas(0..15).len(), 2);
    assert_eq!(words.areas(0..15).len(), 1);
    Ok(())
}

#[test]
fn places_inside_a_letter_or_past_the_end_do_no_harm() {
    let mut app = Tester::new(|ui| {
        let measured = ui.measure("é", &Style::new());
        assert_eq!(measured.caret(1), measured.caret(0));
        assert_eq!(measured.caret(99), measured.caret(2));
        assert!(measured.areas(7..9).is_empty());
        assert!(ui.measure("", &Style::new()).size().height > 0.0);
    });
    app.wait(Duration::ZERO);
}
