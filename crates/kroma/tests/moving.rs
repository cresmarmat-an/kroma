//! Dragging a control of an app's own, and clicks that follow a shape while it is cut.

use std::cell::Cell;
use std::rc::Rc;

use kroma::testing::{Key, Tester};
use kroma::{Area, Painter, Path, Point, Role, State, Ui};

const PANEL: Area = Area::new(100.0, 50.0, 300.0, 200.0);
const RADIUS: f32 = 30.0;

#[derive(Clone, Default)]
struct Seen {
    place: Rc<Cell<Point>>,
    presses: Rc<Cell<u32>>,
    panel_clicks: Rc<Cell<u32>>,
}

/// A panel that makes way for a round knob, which starts at its right edge.
fn window() -> (Tester, Seen) {
    let seen = Seen::default();
    seen.place.set(Point::new(400.0, 150.0));
    let shared = seen.clone();
    let tester = Tester::new(move |ui| panel_and_knob(ui, &shared)).window(600.0, 400.0, 1.0);
    (tester, seen)
}

fn panel_and_knob(ui: &mut Ui, seen: &Seen) {
    let middle = seen.place.get();
    let whole = Path::rounded(Area::new(0.0, 0.0, PANEL.width, PANEL.height), [20.0; 4]);
    let knob = Path::circle((middle.x - PANEL.x, middle.y - PANEL.y), RADIUS);
    let cut = whole.cut(&knob, 10.0, 12.0);
    ui.at(PANEL.x, PANEL.y, |ui| {
        let panel = ui
            .custom(Role::Button, "Panel")
            .size(PANEL.width, PANEL.height);
        let shape = cut.clone().moved(PANEL.x, PANEL.y);
        let panel = panel.draw(move |paint: &mut Painter, panel: &State| {
            paint.fill(&shape, panel.theme.accent);
        });
        if panel.form(cut).clicked() {
            seen.panel_clicks.set(seen.panel_clicks.get() + 1);
        }
    });
    ui.at(middle.x - RADIUS, middle.y - RADIUS, |ui| {
        let knob = ui
            .custom(Role::Button, "Knob")
            .size(RADIUS * 2.0, RADIUS * 2.0);
        let knob = knob.movable();
        let moved = knob.moved();
        seen.place
            .set(Point::new(middle.x + moved.x, middle.y + moved.y));
        if knob.sent_home() {
            seen.place.set(Point::new(400.0, 150.0));
        }
        let knob = knob.draw(|paint: &mut Painter, knob: &State| {
            paint.circle(knob.area.center(), RADIUS, knob.theme.text);
        });
        if knob.clicked() {
            seen.presses.set(seen.presses.get() + 1);
        }
    });
}

#[test]
fn a_drag_moves_and_a_press_clicks() -> Result<(), Box<dyn std::error::Error>> {
    let (mut tester, seen) = window();
    tester.drag("Knob", -150.0, 10.0)?;
    assert_eq!(seen.place.get(), Point::new(250.0, 160.0));
    assert_eq!(seen.presses.get(), 0, "a drag is not a press");
    tester.click("Knob")?;
    assert_eq!(seen.presses.get(), 1);
    assert_eq!(seen.place.get(), Point::new(250.0, 160.0));
    Ok(())
}

#[test]
fn the_keyboard_moves_it_and_brings_it_back() -> Result<(), Box<dyn std::error::Error>> {
    let (mut tester, seen) = window();
    tester.key(Key::Tab);
    tester.key(Key::Tab);
    tester.key(Key::Left);
    tester.key(Key::Down);
    assert_eq!(seen.place.get(), Point::new(390.0, 160.0));
    tester.key(Key::Home);
    assert_eq!(seen.place.get(), Point::new(400.0, 150.0));
    Ok(())
}

#[test]
fn the_panel_is_drawn_and_clicked_only_where_it_is_left() -> Result<(), Box<dyn std::error::Error>>
{
    let (mut tester, seen) = window();
    let beside_knob = (355, 150);
    let is_panel = |tester: &mut Tester| -> Result<bool, Box<dyn std::error::Error>> {
        let shot = tester.screenshot()?;
        Ok(shot.pixel(beside_knob.0, beside_knob.1) == shot.pixel(150, 100))
    };
    assert!(is_panel(&mut tester)?);
    tester.drag("Knob", -20.0, 0.0)?;
    assert!(!is_panel(&mut tester)?, "the gap has moved here");
    tester.click("Panel")?;
    assert_eq!(seen.panel_clicks.get(), 1);
    tester.drag("Knob", -130.0, 0.0)?;
    assert!(
        is_panel(&mut tester)?,
        "the panel closes again behind the knob"
    );
    // The knob is in the middle of the panel now, so that is where a click goes.
    tester.click("Panel")?;
    assert_eq!((seen.panel_clicks.get(), seen.presses.get()), (1, 1));
    Ok(())
}
