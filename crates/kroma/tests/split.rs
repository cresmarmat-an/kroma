//! Panels with an edge that the user can drag.

use kroma::testing::{Event, Key, Pointer, TestError, Tester};
use kroma::{Part, Point, Side, Split, Style, Theme, Ui, rgb};

const WIDTH: f32 = 600.0;
const HEIGHT: f32 = 400.0;

fn halves(ui: &mut Ui, split: Split) {
    ui.margin(0.0);
    ui.split_with(split, |ui, part| {
        let name = match part {
            Part::Panel => "Panel",
            Part::Rest => "Rest",
        };
        ui.custom(kroma::Role::Image, name)
            .size(kroma::Length::Fill(1.0), kroma::Length::Fill(1.0))
            .draw(|_: &mut kroma::Painter, _: &kroma::State| ());
    });
}

fn app(split: Split) -> Tester {
    Tester::new(move |ui| halves(ui, split.clone())).window(WIDTH, HEIGHT, 1.0)
}

fn widths(app: &Tester) -> Result<(f32, f32), TestError> {
    Ok((app.area("Panel")?.width, app.area("Rest")?.width))
}

fn drag_to(app: &mut Tester, x: f32, y: f32) -> Result<(), TestError> {
    app.press("Edge of the panel")?;
    app.send(&[Event::Moved(Pointer::Mouse, Point::new(x, y))]);
    app.release();
    Ok(())
}

#[test]
fn the_edge_stays_where_the_user_can_reach_it() -> Result<(), TestError> {
    let ways = [
        (Side::Left, 5000.0, 200.0),
        (Side::Right, -5000.0, 200.0),
        (Side::Top, 300.0, 5000.0),
        (Side::Bottom, 300.0, -5000.0),
    ];
    for (side, x, y) in ways {
        let mut app = app(Split::new(side, 200.0));
        drag_to(&mut app, x, y)?;
        let edge = app.area("Edge of the panel")?;
        let rest = app.area("Rest")?;
        assert!(
            rest.width >= 48.0 && rest.height >= 48.0,
            "{side:?}: {rest:?}"
        );
        assert!(edge.x >= 0.0 && edge.right() <= WIDTH, "{side:?}: {edge:?}");
        assert!(
            edge.y >= 0.0 && edge.bottom() <= HEIGHT,
            "{side:?}: {edge:?}"
        );
        // And it comes back at once, without a stretch in which nothing happens.
        let before = app.area("Panel")?;
        drag_to(&mut app, 300.0, 200.0)?;
        let after = app.area("Panel")?;
        assert!(
            after.width < before.width || after.height < before.height,
            "{side:?}"
        );
    }
    Ok(())
}

#[test]
fn a_smaller_window_leaves_room_for_both_and_a_larger_one_gives_it_back() -> Result<(), TestError> {
    let app = app(Split::new(Side::Left, 500.0));
    assert_eq!(app.area("Panel")?.width, 500.0);
    let app = app.window(300.0, HEIGHT, 1.0);
    let (_, rest) = widths(&app)?;
    assert_eq!(rest, 48.0);
    let app = app.window(WIDTH, HEIGHT, 1.0);
    assert_eq!(app.area("Panel")?.width, 500.0);
    Ok(())
}

#[test]
fn a_window_too_small_for_both_still_shows_both() -> Result<(), TestError> {
    let app = app(Split::new(Side::Left, 500.0)).window(60.0, HEIGHT, 1.0);
    let (panel, rest) = widths(&app)?;
    assert!(panel > 0.0 && rest > 0.0, "{panel} and {rest}");
    Ok(())
}

#[test]
fn a_share_grows_with_the_window() -> Result<(), TestError> {
    let mut app = app(Split::share(Side::Left, 0.25));
    assert_eq!(app.area("Panel")?.width, 150.0);
    app = app.window(1000.0, HEIGHT, 1.0);
    assert_eq!(app.area("Panel")?.width, 250.0);
    // What the user makes of it is a share too.
    drag_to(&mut app, 500.0, 200.0)?;
    let dragged = app.area("Panel")?.width;
    app = app.window(500.0, HEIGHT, 1.0);
    assert!((app.area("Panel")?.width - dragged / 2.0).abs() <= 1.0);
    Ok(())
}

#[test]
fn a_double_click_puts_the_edge_back() -> Result<(), TestError> {
    let mut app = app(Split::new(Side::Left, 200.0));
    drag_to(&mut app, 400.0, 200.0)?;
    assert!(app.area("Panel")?.width > 300.0);
    app.hover("Edge of the panel")?;
    app.send(&[
        Event::Down(Pointer::Mouse),
        Event::Up(Pointer::Mouse),
        Event::DownAgain(Pointer::Mouse, 2),
        Event::Up(Pointer::Mouse),
    ]);
    assert_eq!(app.area("Panel")?.width, 200.0);
    Ok(())
}

#[test]
fn the_keyboard_moves_the_edge_and_knows_its_ends() -> Result<(), TestError> {
    let mut app = app(Split::new(Side::Left, 200.0));
    app.key(Key::Tab);
    app.key(Key::Right);
    assert_eq!(app.area("Panel")?.width, 216.0);
    app.key(Key::End);
    assert_eq!(app.area("Rest")?.width, 48.0);
    app.key(Key::Home);
    assert_eq!(app.area("Panel")?.width, 48.0);
    let edge = app
        .elements()
        .into_iter()
        .find(|element| &*element.label == "Edge of the panel");
    let value = edge.and_then(|edge| edge.value).expect("it has a number");
    assert_eq!((value.min, value.max), (48.0, WIDTH - 48.0 - 9.0));
    Ok(())
}

#[test]
fn a_thin_edge_takes_no_room_but_is_as_easy_to_catch() -> Result<(), TestError> {
    for side in [Side::Left, Side::Right] {
        let mut app = app(Split::new(side, 200.0).thin());
        let (panel, rest) = widths(&app)?;
        assert_eq!((panel, rest), (200.0, WIDTH - 201.0), "{side:?}");
        assert_eq!(app.area("Edge of the panel")?.width, 9.0);
        let edge = app.area("Edge of the panel")?.center();
        // Four pixels beside the line still take it.
        let at = Point::new(edge.x + 4.0, edge.y);
        let to = Point::new(at.x + 50.0, at.y);
        app.send(&[
            Event::Moved(Pointer::Mouse, at),
            Event::Down(Pointer::Mouse),
            Event::Moved(Pointer::Mouse, to),
            Event::Up(Pointer::Mouse),
        ]);
        let grown = if side == Side::Left { 50.0 } else { -50.0 };
        assert_eq!(widths(&app)?.0, 200.0 + grown, "{side:?}");
    }
    Ok(())
}

#[test]
fn an_app_decides_how_small_the_parts_get() -> Result<(), TestError> {
    let mut app = app(Split::new(Side::Left, 200.0).smallest(120.0, 240.0));
    drag_to(&mut app, 0.0, 200.0)?;
    assert_eq!(app.area("Panel")?.width, 120.0);
    drag_to(&mut app, 599.0, 200.0)?;
    assert_eq!(app.area("Rest")?.width, 240.0);
    Ok(())
}

#[test]
fn a_split_in_a_split_keeps_its_edge_in_reach() -> Result<(), TestError> {
    let mut app = Tester::new(|ui| {
        ui.margin(0.0);
        ui.split(Side::Left, 100.0, |ui, part| match part {
            Part::Panel => {
                ui.text("Outer");
            }
            Part::Rest => halves(ui, Split::new(Side::Right, 900.0)),
        });
    })
    .window(WIDTH, HEIGHT, 1.0);
    assert_eq!(app.area("Rest")?.width, 48.0);
    // Making the outer panel wider takes the room from the inner one.
    drag_to(&mut app, 300.0, 200.0)?;
    assert_eq!(app.area("Rest")?.width, 48.0);
    Ok(())
}

#[test]
fn a_theme_gives_the_edge_a_color_of_its_own() -> Result<(), TestError> {
    let (red, green) = (rgb(0xff0000), rgb(0x00ff00));
    let edge = Style::new().fill(red).hovered(|edge| edge.fill(green));
    for split in [
        Split::new(Side::Left, 200.0),
        Split::new(Side::Left, 200.0).thin(),
    ] {
        let theme = Theme::dark()
            .motion(0.0)
            .control("split_edge", edge.clone());
        let mut app = app(split).theme(theme);
        let middle = app.area("Edge of the panel")?.center();
        let mut color = || -> Result<_, TestError> {
            let picture = app.screenshot()?;
            let row = (0..WIDTH as u32).filter_map(|x| picture.pixel(x, middle.y as u32));
            let count = |wanted| row.clone().filter(|pixel| pixel[..3] == wanted).count();
            let found = (count([255, 0, 0]), count([0, 255, 0]));
            app.hover("Edge of the panel")?;
            Ok(found)
        };
        assert_eq!(color()?, (1, 0));
        let (still_red, lit) = color()?;
        assert!(still_red == 0 && lit > 0, "{still_red} {lit}");
    }
    Ok(())
}
