//! Tick boxes, tabs, trees, split panels, and the text box for many lines.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use kroma::testing::{Event, Key, TestError, Tester};
use kroma::{Column, Length, Part, Role, Side, Table, Ui};

/// An app over something that the test can look into.
fn app_with<T: Clone + 'static>(
    start: T,
    mut view: impl FnMut(&mut Ui, &mut T) + 'static,
) -> (Tester, impl Fn() -> T) {
    let shared = Rc::new(RefCell::new(start));
    let seen = shared.clone();
    let app = Tester::new(move |ui| view(ui, &mut shared.borrow_mut()));
    (app, move || seen.borrow().clone())
}

#[test]
fn boxes_are_ticked_one_by_one_and_circles_one_at_a_time() -> Result<(), TestError> {
    let (mut app, state) = app_with((false, 1), |ui, (wrap, size)| {
        ui.checkbox("Wrap", wrap);
        ui.radio_group(|ui| {
            for (index, name) in ["Small", "Medium", "Large"].into_iter().enumerate() {
                ui.radio(name, size, index);
            }
        });
        ui.button("After");
    });
    app.click("Wrap")?;
    app.click("Large")?;
    assert_eq!(state(), (true, 2));

    // The group is one stop for the Tab key, and arrows pick inside it.
    app.click("Wrap")?;
    app.key(Key::Tab);
    app.key(Key::Up);
    assert_eq!(state(), (false, 1));
    app.key(Key::Tab);
    app.key(Key::Down);
    assert_eq!(state(), (false, 1));
    Ok(())
}

#[test]
fn tabs_change_the_page() -> Result<(), TestError> {
    let (mut app, page) = app_with(0, |ui, page| {
        ui.tabs(page, &["First", "Second", "Third"]);
        ui.text(format!("Page {page}"));
    });
    app.click("Second")?;
    assert!(app.has("Page 1"));
    app.key(Key::Right);
    assert_eq!(page(), 2);
    app.key(Key::Home);
    assert_eq!(page(), 0);
    Ok(())
}

#[test]
fn branches_fold_with_the_arrow_the_keys_and_two_clicks() -> Result<(), TestError> {
    let (mut app, picked) = app_with(String::new(), |ui, picked| {
        ui.tree(|ui| {
            ui.branch("Level", |ui| {
                for name in ["Camera", "Sun"] {
                    if ui.leaf(name).selected(picked == name).clicked() {
                        *picked = name.to_owned();
                    }
                }
            });
        });
    });
    app.click("Sun")?;
    assert_eq!(picked(), "Sun");
    app.click("Level")?;
    assert!(app.has("Sun"), "one click on the name only picks it");
    app.key(Key::Left);
    assert!(!app.has("Sun"));
    app.key(Key::Right);
    assert!(app.has("Sun"));
    app.key(Key::Down);
    app.key(Key::Enter);
    assert_eq!(picked(), "Camera");
    let level = app
        .elements()
        .into_iter()
        .find(|node| &*node.label == "Level");
    assert_eq!(level.and_then(|node| node.expanded), Some(true));
    Ok(())
}

#[test]
fn an_edge_moves_with_the_mouse_and_the_arrow_keys() -> Result<(), TestError> {
    let mut app = Tester::new(|ui| {
        ui.split(Side::Left, 200.0, |ui, part| match part {
            Part::Panel => {
                ui.button("Panel").width(Length::Fill(1.0));
            }
            Part::Rest => {
                ui.split(Side::Bottom, 100.0, |ui, part| match part {
                    Part::Panel => {
                        ui.button("Log").height(Length::Fill(1.0));
                    }
                    Part::Rest => {
                        ui.text("Picture");
                    }
                });
            }
        });
    });
    let sizes = |app: &Tester| -> Result<(f32, f32), TestError> {
        Ok((app.area("Panel")?.width, app.area("Log")?.height))
    };
    assert_eq!(sizes(&app)?, (200.0, 100.0));
    let edges: Vec<_> = app
        .elements()
        .into_iter()
        .filter(|node| node.role == Role::Separator)
        .map(|node| node.area)
        .collect();
    let [left, bottom] = edges[..] else {
        panic!("there are two edges: {edges:?}");
    };
    for (edge, x, y) in [(left, 40.0, 0.0), (bottom, 0.0, 30.0)] {
        let start = edge.center();
        let mouse = kroma::testing::Pointer::Mouse;
        app.send(&[
            Event::Moved(mouse, start),
            Event::Down(mouse),
            Event::Moved(mouse, kroma::Point::new(start.x + x, start.y + y)),
            Event::Up(mouse),
        ]);
    }
    assert_eq!(sizes(&app)?, (240.0, 70.0));
    // On to the log, around to the panel, and to its edge.
    for _ in 0..3 {
        app.key(Key::Tab);
    }
    app.key(Key::Right);
    assert_eq!(sizes(&app)?, (256.0, 70.0));
    Ok(())
}

#[test]
fn long_texts_wrap_scroll_and_follow_the_caret() -> Result<(), TestError> {
    let (mut app, text) = app_with(String::new(), |ui, text| {
        ui.text_area("Letter", text).width(200.0).height(80.0);
        ui.button("Send");
    });
    app.click("Letter")?;
    app.type_text("Dear Ana,");
    app.key(Key::Enter);
    app.type_text("a line that is much too long for so small a box");
    assert_eq!(
        text(),
        "Dear Ana,\na line that is much too long for so small a box"
    );
    // Up and down go by what the user sees, not by paragraphs.
    app.key(Key::Up);
    app.type_text("|");
    let wrapped = text();
    let place = wrapped.find('|').unwrap_or_default();
    assert!(place > 10 && place < wrapped.len() - 1, "{wrapped}");

    let before = app.screenshot()?;
    for _ in 0..12 {
        app.key(Key::Enter);
    }
    app.wait(Duration::from_secs(1));
    let after = app.screenshot()?;
    let row = |picture: &kroma::testing::Screenshot| -> Vec<Option<[u8; 4]>> {
        (0..200).map(|x| picture.pixel(24 + x, 24 + 14)).collect()
    };
    assert_ne!(
        row(&before),
        row(&after),
        "the first line has scrolled away"
    );
    app.key(Key::Tab);
    app.key(Key::Enter);
    assert!(!text().ends_with('\n'), "Tab leaves the box");
    Ok(())
}

#[test]
fn a_table_sorts_picks_and_opens_any_number_of_rows() -> Result<(), TestError> {
    let table = Table::new([
        Column::new("Name"),
        Column::new("Size").width(80.0).at_end(),
    ]);
    let (mut app, state) = app_with((table, Vec::new()), |ui, (table, opened)| {
        ui.table("Files", table, 100_000, |ui, row, column| {
            ui.text(format!("{} {row}", ["File", "Size"][column]));
        });
        opened.extend(table.opened());
    });
    assert!(app.has("File 3") && !app.has("File 300"));
    app.click("File 3")?;
    assert_eq!(state().0.picked(), Some(3));
    app.key(Key::Down);
    app.key(Key::Enter);
    assert_eq!((state().0.picked(), state().1), (Some(4), vec![4]));

    app.key(Key::End);
    app.wait(Duration::from_secs(1));
    assert_eq!(state().0.picked(), Some(99_999));
    assert!(app.has("File 99999") && !app.has("File 3"));

    app.click("Size")?;
    app.click("Size")?;
    let sorted = state().0.sorted().map(|by| (by.column, by.backwards));
    assert_eq!(sorted, Some((1, true)));
    assert_eq!(state().0.picked(), None);
    Ok(())
}

#[test]
fn the_app_decides_which_branches_are_open() -> Result<(), TestError> {
    let (mut app, state) = app_with((false, 0), |ui, (open, changes)| {
        if ui.button("Open all").clicked() {
            *open = true;
        }
        ui.tree(|ui| {
            let folder = ui.branch_open("Folder", open, |ui| {
                ui.leaf("File");
            });
            *changes += u32::from(folder.changed());
        });
    });
    assert!(!app.has("File"), "it starts folded");
    app.click("Open all")?;
    assert!(app.has("File"));
    // Left and right fold it, and the app's own variable follows.
    app.click("Folder")?;
    app.key(Key::Left);
    assert_eq!((app.has("File"), state()), (false, (false, 1)));
    app.key(Key::Right);
    assert_eq!((app.has("File"), state()), (true, (true, 2)));
    Ok(())
}

#[test]
fn a_dialog_can_be_wider() -> Result<(), TestError> {
    let app = |widest, window| {
        Tester::new(move |ui| {
            ui.dialog_sized("Settings", &mut true, widest, |ui| {
                ui.custom(kroma::Role::Image, "Wide")
                    .size(kroma::Length::Fill(1.0), 20.0)
                    .draw(|_: &mut kroma::Painter, _: &kroma::State| ());
                ui.text("words ".repeat(100));
            });
        })
        .window(window, 600.0, 1.0)
    };
    assert_eq!(app(700.0, 1000.0).area("Settings")?.width, 700.0);
    assert!(app(700.0, 500.0).area("Settings")?.width < 500.0);
    Ok(())
}
