//! Uses the controls the way a person does, through the public API only.

use std::cell::Cell;
use std::rc::Rc;

use kroma::testing::{TestError, Tester};
use kroma::{Painter, Role, State, Style, Theme, Ui, rgb};
use kroma_core::input::{Event, Key, Pointer};

/// A variable the test and the app can both see.
fn shared<T: Copy>(value: T) -> (Rc<Cell<T>>, Rc<Cell<T>>) {
    let cell = Rc::new(Cell::new(value));
    (cell.clone(), cell)
}

fn counter() -> Tester {
    let mut count = 0;
    Tester::new(move |ui| {
        ui.heading(format!("Count: {count}"));
        if ui.button("Add one").clicked() {
            count += 1;
        }
    })
}

#[test]
fn the_counter_counts() -> Result<(), TestError> {
    let mut app = counter();
    app.click("Add one")?;
    app.click("Add one")?;
    assert!(app.has("Count: 2"));
    assert_eq!(
        app.click("Remove one"),
        Err(TestError::NotFound("Remove one".into()))
    );
    Ok(())
}

#[test]
fn a_custom_look_behaves_like_the_default_one() -> Result<(), TestError> {
    fn flat(paint: &mut Painter, button: &State) {
        paint.rect(button.area, button.theme.accent);
    }
    let count = |custom: bool| {
        let (seen, clicks) = shared(0);
        let app = Tester::new(move |ui| {
            let mut button = ui.button("Play");
            if custom {
                button = button.look(flat);
            }
            if button.clicked() {
                clicks.set(clicks.get() + 1);
            }
        });
        (app, seen)
    };
    for custom in [false, true] {
        let (mut app, seen) = count(custom);
        app.click("Play")?;
        app.key(Key::Tab);
        app.key(Key::Space);
        app.key(Key::Enter);
        assert_eq!(seen.get(), 3, "custom look: {custom}");
        let button = app.elements().remove(1);
        assert_eq!((button.role, &*button.label), (Role::Button, "Play"));
    }
    Ok(())
}

#[test]
fn sliders_drag_step_and_stop_at_the_ends() -> Result<(), TestError> {
    let (seen, volume) = shared(0.5);
    let mut app = Tester::new(move |ui| {
        let mut now = volume.get();
        ui.slider("Volume", &mut now, 0.0..=1.0);
        volume.set(now);
    });
    app.drag("Volume", 41.0, 0.0)?;
    assert!((seen.get() - 0.75).abs() < 0.01, "{}", seen.get());
    app.key(Key::Left);
    assert!((seen.get() - 0.70).abs() < 0.01, "{}", seen.get());
    app.drag("Volume", 5000.0, 0.0)?;
    assert_eq!(seen.get(), 1.0);
    app.key(Key::Home);
    assert_eq!(seen.get(), 0.0);
    Ok(())
}

#[test]
fn toggles_switch_and_say_so() -> Result<(), TestError> {
    let (seen, dark) = shared(false);
    let mut app = Tester::new(move |ui| {
        let mut now = dark.get();
        ui.toggle("Dark mode", &mut now);
        dark.set(now);
    });
    app.click("Dark mode")?;
    assert!(seen.get());
    assert_eq!(app.elements()[1].on, Some(true));
    Ok(())
}

#[test]
fn two_fingers_press_two_buttons() -> Result<(), TestError> {
    let (seen, held) = shared(0);
    let mut app = Tester::new(move |ui| {
        ui.row(|ui| {
            let left = ui.button("Shift").pressed();
            let right = ui.button("A").pressed();
            held.set(usize::from(left) + usize::from(right));
        });
    });
    let (shift, letter) = (app.area("Shift")?.center(), app.area("A")?.center());
    let (one, two) = (Pointer::Finger(1), Pointer::Finger(2));
    app.send(&[Event::Moved(one, shift), Event::Down(one)]);
    app.send(&[Event::Moved(two, letter), Event::Down(two)]);
    assert_eq!(seen.get(), 2);
    app.send(&[Event::Up(two)]);
    assert_eq!(seen.get(), 1);
    Ok(())
}

#[test]
fn themes_can_differ_by_panel() {
    let app = Tester::new(|ui| {
        ui.themed(
            &Theme::dark().button(Style::new().padding(100.0, 50.0)),
            |ui: &mut Ui| {
                ui.button("Large");
            },
        );
        ui.button("Normal");
    });
    let height = |label| app.area(label).map(|area| area.height).unwrap_or_default();
    assert!(height("Large") > height("Normal") * 2.0);
}

#[test]
fn rows_wrap_and_spacers_push() -> Result<(), TestError> {
    let app = Tester::new(|ui| {
        ui.row(|ui| {
            ui.button("Back");
            ui.spacer();
            ui.button("Next");
        })
        .width(kroma::Length::Fill(1.0));
    });
    assert_eq!(app.area("Next")?.right(), 720.0 - 24.0);
    Ok(())
}

#[test]
fn a_frame_shows_what_was_asked_for() -> Result<(), TestError> {
    let orange = rgb(0xff6b35);
    let mut app = Tester::new(move |ui| {
        ui.button("Go")
            .style(Style::new().fill(orange).border(0.0, orange));
    });
    let area = app.area("Go")?;
    let picture = app.screenshot()?;
    let at = |x: f32, y: f32| picture.pixel(x as u32, y as u32);
    assert_eq!(at(area.x + 6.0, area.center().y), Some([255, 107, 53, 255]));
    assert_eq!(
        at(area.right() + 20.0, area.center().y),
        Some([0x1f, 0x21, 0x22, 255])
    );
    assert_eq!(picture.pixel(picture.width, 0), None);
    Ok(())
}

#[test]
fn text_is_as_sharp_as_the_pixels_allow() -> Result<(), TestError> {
    let mut app = Tester::new(|ui| {
        ui.text("HHHH").style(Style::new().font_size(16.0));
    });
    let area = app.area("HHHH")?;
    let picture = app.screenshot()?;
    let row = |y: u32| -> u32 {
        let columns = area.x as u32..area.right() as u32;
        columns
            .filter_map(|x| picture.pixel(x, y))
            .map(|pixel| u32::from(pixel[0]))
            .sum()
    };
    let rows: Vec<u32> = (area.y as u32..area.bottom() as u32).map(row).collect();
    // There is room above the letters.
    let empty = rows[0];
    // The bottom of a letter lands on a pixel edge, so there is no gray row under it.
    let last = rows
        .iter()
        .rposition(|&sum| sum > empty)
        .expect("the letters are drawn");
    assert!(
        rows[last] - empty > (rows[last - 1] - empty) / 2,
        "the last row is only a smear: {rows:?}"
    );
    Ok(())
}

#[test]
fn a_held_control_knows_where_the_pointer_is() -> Result<(), TestError> {
    let (seen, wrote) = shared(None);
    let mut app = Tester::new(move |ui| {
        let mut pad = ui.custom(Role::Slider, "Pad").size(100.0, 60.0);
        wrote.set(pad.held_at().map(|point| (point.x, point.y)));
        pad.draw(|_: &mut Painter, _: &State| {});
    });
    assert_eq!(seen.get(), None);

    app.press("Pad")?;
    assert_eq!(seen.get(), Some((50.0, 30.0)));
    app.release();
    assert_eq!(seen.get(), None);
    Ok(())
}
