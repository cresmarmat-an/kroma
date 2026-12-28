//! Rows, bars and the limits of their sizes.

use kroma::testing::{TestError, Tester};
use kroma::{Length, Ui};

const NARROW: f32 = 260.0;

fn three(ui: &mut Ui) {
    for name in ["First button", "Second button", "Third button"] {
        ui.button(name);
    }
}

fn tops(app: &Tester) -> Result<[f32; 3], TestError> {
    let top = |name| app.area(name).map(|area| area.y);
    Ok([
        top("First button")?,
        top("Second button")?,
        top("Third button")?,
    ])
}

#[test]
fn a_row_wraps_unless_it_is_told_not_to() -> Result<(), TestError> {
    let wraps = Tester::new(|ui| {
        ui.row(three);
    })
    .window(NARROW, 200.0, 1.0);
    let [first, _, third] = tops(&wraps)?;
    assert!(third > first);

    let app = Tester::new(|ui| {
        ui.row(three).wrap(false).width(Length::Fill(1.0));
    })
    .window(NARROW, 200.0, 1.0);
    let [first, second, third] = tops(&app)?;
    assert_eq!((first, second), (second, third));
    let last = app.area("Third button")?;
    assert!(last.right() <= NARROW, "it stays in the window: {last:?}");
    assert!(last.x > app.area("Second button")?.right());
    Ok(())
}

#[test]
fn in_a_narrow_bar_texts_give_way_to_buttons() -> Result<(), TestError> {
    const WORDS: &str = "A long line about what is going on";
    let app = |width| {
        Tester::new(|ui| {
            ui.bar(|ui| {
                ui.button("Save it");
                ui.text(WORDS);
                ui.button("Leave");
            });
        })
        .window(width, 200.0, 1.0)
    };
    let (wide, narrow) = (app(900.0), app(NARROW));
    for name in ["Save it", "Leave"] {
        assert_eq!(wide.area(name)?.size(), narrow.area(name)?.size());
    }
    let (before, after) = (wide.area(WORDS)?, narrow.area(WORDS)?);
    assert!(after.width < before.width);
    assert_eq!(after.height, before.height, "it stays on one line");
    assert!(narrow.area("Leave")?.right() <= NARROW);
    Ok(())
}

#[test]
fn a_bar_is_as_wide_as_the_window_and_a_spacer_pushes_things_apart() -> Result<(), TestError> {
    let app = Tester::new(|ui| {
        ui.margin(0.0);
        ui.bar(|ui| {
            ui.button("Left");
            ui.spacer();
            ui.button("Right");
        });
    })
    .window(500.0, 200.0, 1.0);
    assert_eq!(app.area("Left")?.x, 0.0);
    assert_eq!(app.area("Right")?.right(), 500.0);
    Ok(())
}

#[test]
fn a_smallest_size_holds_for_an_empty_container() -> Result<(), TestError> {
    let app = Tester::new(|ui| {
        ui.margin(0.0);
        ui.column(|_| ()).min_size(120.0, 40.0);
        ui.text("Below");
    });
    assert!(app.area("Below")?.y >= 40.0);
    Ok(())
}
