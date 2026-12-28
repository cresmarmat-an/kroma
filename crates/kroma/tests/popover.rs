//! Small panels beside a control, and things that are dragged onto others.

use std::cell::RefCell;
use std::rc::Rc;

use kroma::testing::{Event, Key, Pointer, TestError, Tester};
use kroma::{Point, Ui};

fn filter() -> Tester {
    let (mut open, mut words, mut picked) = (false, String::new(), 0);
    let mut behind = 0;
    Tester::new(move |ui| {
        let button = ui.button("Filter");
        open |= button.clicked();
        button.popover(&mut open, |ui| {
            ui.text_field("Contains", &mut words);
            ui.select("Kind", &mut picked, &["All", "Lines"]);
        });
        behind += usize::from(ui.button("Behind").clicked());
        ui.text(format!("{behind} behind"));
    })
}

#[test]
fn a_popover_takes_keys_and_stays_open_while_it_is_used() -> Result<(), TestError> {
    let mut app = filter();
    assert!(!app.has("Contains"));
    app.click("Filter")?;
    let (button, field) = (app.area("Filter")?, app.area("Contains")?);
    assert!(field.y > button.y + button.height, "it is below the button");
    // The first thing in it has the keyboard, and arrows and letters are for that.
    app.type_text("ab");
    app.key(Key::Left);
    app.type_text("c");
    assert_eq!(app.text("Contains")?, "acb");
    app.key(Key::Tab);
    app.key(Key::Tab);
    assert!(app.has("Contains"), "Tab stays in it");
    app.send(&[Event::Blurred]);
    assert!(app.has("Contains"), "another window may show something");
    app.key(Key::Escape);
    assert!(!app.has("Contains"));
    Ok(())
}

#[test]
fn a_press_outside_closes_a_popover_and_does_nothing_else() -> Result<(), TestError> {
    let mut app = filter();
    app.click("Filter")?;
    app.click("Kind")?;
    assert!(app.has("Lines"));
    // The list lies over the panel. A press on the panel only closes the list.
    app.click("Contains")?;
    assert!(app.has("Contains") && !app.has("Lines"));
    app.click("Kind")?;
    app.send(&[Event::Moved(Pointer::Mouse, Point::new(700.0, 500.0))]);
    app.send(&[Event::Down(Pointer::Mouse), Event::Up(Pointer::Mouse)]);
    assert!(!app.has("Contains") && !app.has("Lines"));

    app.click("Filter")?;
    let button = app.area("Filter")?;
    let on_it = Point::new(button.x + 2.0, button.y + 2.0);
    app.send(&[Event::Moved(Pointer::Mouse, on_it)]);
    app.send(&[Event::Down(Pointer::Mouse), Event::Up(Pointer::Mouse)]);
    assert!(!app.has("Contains"), "its own button closes it too");
    assert!(app.has("0 behind"));
    Ok(())
}

#[test]
fn the_app_can_close_a_popover() -> Result<(), TestError> {
    let mut open = true;
    let mut app = Tester::new(move |ui| {
        let mut done = false;
        ui.button("More").popover(&mut open, |ui| {
            done = ui.button("Done").clicked();
        });
        open &= !done;
    });
    app.click("Done")?;
    assert!(!app.has("Done"));
    Ok(())
}

/// Two fruits that can be dragged, a basket for them, and a box for numbers.
fn shop(clicks: &Rc<RefCell<Vec<String>>>) -> Tester {
    let clicks = Rc::clone(clicks);
    let (mut basket, mut sum) = (Vec::<String>::new(), 0);
    Tester::new(move |ui: &mut Ui| {
        for fruit in ["Apple", "Pear"] {
            let button = ui.button(fruit);
            if button.clicked() {
                clicks.borrow_mut().push(fruit.to_owned());
            }
            button.drag_source(|| fruit.to_owned());
        }
        ui.text("Something plain").drag_source(|| 7_u32);
        let mut area = ui.card(|ui| {
            ui.text(format!("Basket: {}", basket.join(",")));
        });
        let zone = area.drop_target::<String>();
        let over = zone.over.is_some();
        if let Some((fruit, at)) = zone.dropped {
            assert!(at.x > 0.0 && at.y > 0.0);
            basket.push(fruit);
        }
        let numbers = ui
            .card(|ui| {
                ui.text("Numbers");
            })
            .drop_target::<u32>();
        ui.text(format!("over: {over} {}", numbers.over.is_some()));
        sum += numbers.dropped.map_or(0, |(number, _)| number);
        ui.text(format!("sum: {sum}"));
    })
}

fn go_to(app: &mut Tester, label: &str) -> Result<(), TestError> {
    let area = app.area(label)?;
    app.send(&[Event::Moved(Pointer::Mouse, area.center())]);
    Ok(())
}

#[test]
fn something_can_be_dragged_onto_what_takes_it() -> Result<(), TestError> {
    let clicks = Rc::default();
    let mut app = shop(&clicks);
    app.press("Apple")?;
    go_to(&mut app, "Basket: ")?;
    assert!(app.has("over: true false"));
    go_to(&mut app, "Numbers")?;
    assert!(app.has("over: false false"), "a word is no number");
    go_to(&mut app, "Basket: ")?;
    app.release();
    assert!(app.has("Basket: Apple"));
    assert!(clicks.borrow().is_empty(), "a drag is no click");

    app.click("Pear")?;
    assert_eq!(*clicks.borrow(), ["Pear"]);

    app.press("Something plain")?;
    go_to(&mut app, "Numbers")?;
    assert!(app.has("over: false true"));
    app.release();
    assert!(app.has("sum: 7"));
    Ok(())
}

#[test]
fn escape_calls_a_drag_off() -> Result<(), TestError> {
    let clicks = Rc::default();
    let mut app = shop(&clicks);
    app.press("Apple")?;
    go_to(&mut app, "Basket: ")?;
    app.key(Key::Escape);
    assert!(app.has("over: false false"));
    app.release();
    assert!(app.has("Basket: "));

    // Nor is anything dropped once the window has lost the keyboard, or outside the window.
    app.press("Apple")?;
    go_to(&mut app, "Basket: ")?;
    app.send(&[Event::Blurred]);
    app.release();
    app.press("Apple")?;
    go_to(&mut app, "Basket: ")?;
    app.send(&[Event::Left(Pointer::Mouse)]);
    assert!(app.has("over: false false"));
    app.release();
    assert!(app.has("Basket: "));
    assert!(clicks.borrow().is_empty());
    Ok(())
}

#[test]
fn nothing_lands_behind_a_popover() -> Result<(), TestError> {
    let (mut open, mut dropped) = (true, 0);
    let mut app = Tester::new(move |ui| {
        ui.button("Colors").popover(&mut open, |ui| {
            ui.text("Red").drag_source(|| 1_u8);
            ui.text("Nothing here");
        });
        let mut page = ui.card(|ui| {
            for line in 0..30 {
                ui.text(format!("Line {line}"));
            }
        });
        dropped += usize::from(page.drop_target::<u8>().dropped.is_some());
        ui.text(format!("{dropped} dropped"));
    })
    .window(500.0, 1200.0, 1.0);
    app.press("Red")?;
    go_to(&mut app, "Nothing here")?;
    app.release();
    assert!(app.has("0 dropped"), "the panel is in between");
    app.press("Red")?;
    go_to(&mut app, "Line 25")?;
    app.release();
    assert!(app.has("1 dropped") && app.has("Red"));
    Ok(())
}

#[test]
fn an_app_learns_where_something_is_in_the_window() -> Result<(), TestError> {
    let mut app = Tester::new(|ui| {
        let mut wide = false;
        ui.scroll(|ui| {
            for line in 0..60 {
                ui.text(format!("Row {line}"));
            }
            let area = ui.button("Here").area();
            wide = area.is_some_and(|area| area.width > 0.0);
            ui.text(format!("{:.0}", area.unwrap_or_default().y));
        });
        assert!(ui.window_handle().is_none(), "a test has no window");
        ui.text(format!("seen: {wide}"));
    });
    app.wait(std::time::Duration::from_millis(50));
    assert!(app.has("seen: true"));
    let y = app.area("Here")?.y;
    assert!(app.has(&format!("{y:.0}")));
    app.scroll("Row 3", 0.0, 100.0)?;
    app.wait(std::time::Duration::from_secs(2));
    let moved = app.area("Here")?.y;
    assert!((y - moved).abs() > 50.0);
    assert!(app.has(&format!("{moved:.0}")));
    Ok(())
}
