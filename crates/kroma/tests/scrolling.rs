//! Scrolls the way a person does, through the public API only.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use kroma::testing::{TestError, Tester};
use kroma::{Painter, Point, State, Ui, rgb};
use kroma_core::input::{Event, Key, Pointer};

const ROW: f32 = 40.0;
const FINGER: Pointer = Pointer::Finger(1);

/// Thirty buttons in a room for five, and what was clicked last.
fn buttons() -> (Tester, Rc<Cell<Option<usize>>>) {
    let clicked = Rc::new(Cell::new(None));
    let last = clicked.clone();
    let app = Tester::new(move |ui| {
        ui.scroll(|ui| {
            for number in 0..30 {
                if ui.button(format!("Button {number}")).height(32.0).clicked() {
                    last.set(Some(number));
                }
            }
        })
        .height(5.0 * ROW);
        ui.button("After");
    });
    (app, clicked)
}

#[test]
fn the_wheel_brings_the_rest_into_reach() -> Result<(), TestError> {
    let (mut app, clicked) = buttons();
    let (first, twenty) = (app.area("Button 0")?, app.area("Button 20")?);
    app.scroll("Button 0", 0.0, 20.0 * ROW)?;
    assert_eq!(app.area("Button 20")?.y, first.y);
    assert_eq!(app.area("Button 0")?.y, first.y - (twenty.y - first.y));
    app.click("Button 20")?;
    assert_eq!(clicked.get(), Some(20));
    Ok(())
}

#[test]
fn what_is_scrolled_away_can_not_be_clicked() -> Result<(), TestError> {
    let (mut app, clicked) = buttons();
    app.click("Button 25")?;
    assert_eq!(clicked.get(), None);
    let after = app.area("After")?;
    assert!(after.y < app.area("Button 25")?.y, "nothing pushed it down");
    Ok(())
}

#[test]
fn tab_shows_what_it_goes_to() -> Result<(), TestError> {
    let (mut app, clicked) = buttons();
    for _ in 0..12 {
        app.key(Key::Tab);
    }
    let view = app.area("Button 0")?;
    let focused = app.area("Button 11")?;
    assert!(view.y < 0.0, "the first button has made room");
    assert!(focused.y > 0.0 && focused.bottom() < app.area("After")?.y);
    app.key(Key::Enter);
    assert_eq!(clicked.get(), Some(11));
    app.key(Key::End);
    assert!(app.area("Button 29")?.bottom() < app.area("After")?.y);
    app.key(Key::Home);
    assert!(app.area("Button 0")?.y > 0.0);
    Ok(())
}

#[test]
fn a_finger_scrolls_without_clicking() -> Result<(), TestError> {
    let (mut app, clicked) = buttons();
    let start = app.area("Button 3")?.center();
    let at = |up: f32| Event::Moved(FINGER, Point::new(start.x, start.y - up));
    app.send(&[
        at(0.0),
        Event::Down(FINGER),
        at(30.0),
        at(80.0),
        Event::Up(FINGER),
    ]);
    assert_eq!(clicked.get(), None);
    assert!(app.area("Button 3")?.center().y <= start.y - 80.0);

    let shown = app.area("Button 6")?.center();
    app.send(&[
        Event::Moved(FINGER, shown),
        Event::Down(FINGER),
        Event::Up(FINGER),
    ]);
    assert_eq!(clicked.get(), Some(6), "a tap still clicks");
    Ok(())
}

#[test]
fn a_finger_on_a_slider_moves_the_slider() -> Result<(), TestError> {
    let value = Rc::new(Cell::new(0.5));
    let volume = value.clone();
    let mut app = Tester::new(move |ui| {
        ui.scroll(|ui| {
            let mut now = volume.get();
            ui.slider("Volume", &mut now, 0.0..=1.0);
            volume.set(now);
            for number in 0..30 {
                ui.text(format!("Line {number}"));
            }
        })
        .height(100.0);
    });
    let start = app.area("Volume")?.center();
    app.send(&[
        Event::Moved(FINGER, start),
        Event::Down(FINGER),
        Event::Moved(FINGER, Point::new(start.x + 30.0, start.y - 40.0)),
        Event::Up(FINGER),
    ]);
    assert!(value.get() > 0.6);
    assert_eq!(app.area("Volume")?.center(), start);
    Ok(())
}

#[test]
fn a_million_rows_cost_no_more_than_what_shows() -> Result<(), TestError> {
    let described = Rc::new(RefCell::new(Vec::new()));
    let seen = described.clone();
    let mut app = Tester::new(move |ui: &mut Ui| {
        seen.borrow_mut().clear();
        let seen = seen.clone();
        ui.list(1_000_000, 32.0, move |ui, index| {
            seen.borrow_mut().push(index);
            ui.text(format!("Row {index}"));
        })
        .height(320.0);
    });
    assert!(described.borrow().len() < 40);
    app.scroll("Row 0", 0.0, 320_000.0)?;
    assert!(app.has("Row 10000") && !app.has("Row 0"));
    assert!(described.borrow().len() < 40);
    app.key(Key::End);
    let last = app.area("Row 999999")?;
    assert!(last.bottom() < 24.0 + 320.0);
    Ok(())
}

#[test]
fn a_log_follows_its_end() -> Result<(), TestError> {
    let lines = Rc::new(Cell::new(50));
    let count = lines.clone();
    let mut app = Tester::new(move |ui| {
        ui.scroll(|ui| {
            for number in 0..count.get() {
                ui.text(format!("Line {number}"));
            }
        })
        .height(200.0)
        .follow_end();
        ui.button("Refresh");
    });
    let end = app.area("Line 49")?;
    lines.set(80);
    app.click("Refresh")?;
    assert_eq!(app.area("Line 79")?.y, end.y);
    Ok(())
}

#[test]
fn the_handle_shows_and_can_be_replaced() -> Result<(), TestError> {
    let picture = |custom: bool| {
        let red = |paint: &mut Painter, handle: &State| paint.rect(handle.area, rgb(0xff0000));
        Tester::new(move |ui| {
            let mut list = ui
                .scroll(|ui| {
                    for number in 0..30 {
                        ui.text(format!("Line {number}"));
                    }
                })
                .width(200.0)
                .height(200.0);
            if custom {
                list = list.bar(red);
            }
            let _ = list;
        })
        .screenshot()
    };
    // The window's own space is 24, and the handle sits 2 to 8 from the edge.
    let (x, y) = (24 + 200 - 5, 24 + 10);
    let plain = picture(false)?.pixel(x, y);
    assert_ne!(plain, picture(false)?.pixel(100, 23), "a handle is there");
    assert_eq!(picture(true)?.pixel(x, y), Some([255, 0, 0, 255]));
    Ok(())
}

#[test]
fn a_long_list_never_describes_more_than_a_window_can_show() {
    let described = Rc::new(Cell::new(0));
    let count = described.clone();
    // Neither the row nor the card is told how tall it is.
    let app = Tester::new(move |ui| {
        count.set(0);
        let row = |ui: &mut Ui, index: usize| {
            count.set(count.get() + 1);
            ui.text(format!("Row {index}"));
        };
        ui.row(|ui| {
            ui.list(1_000_000, 32.0, row);
            ui.card(|ui| {
                ui.list(1_000_000, 32.0, row);
            });
        });
    });
    assert!(app.has("Row 0"));
    assert!((1..200).contains(&described.get()), "{}", described.get());
}
