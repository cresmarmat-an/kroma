//! Making everything in a window larger or smaller.

use kroma::testing::{TestError, Tester};
use kroma::{Color, Painter, Role, State, Window, rgb};

const MARK: Color = rgb(0xe6283c);

/// A red square in the corner of a window that takes another zoom with every click.
fn square(zooms: &'static [f32]) -> Tester {
    let mut clicks = 0;
    Tester::new(move |ui| {
        ui.margin(0.0);
        if ui
            .custom(Role::Button, "Square")
            .size(40.0, 40.0)
            .draw(|painter: &mut Painter, state: &State| {
                painter.rect(state.area, MARK);
            })
            .clicked()
        {
            clicks += 1;
        }
        ui.set_zoom(zooms[clicks % zooms.len()]);
        let size = ui.window_size();
        ui.text(format!("{} {} by {}", ui.zoom(), size.width, size.height));
    })
}

/// How many pixels of the first row are red.
fn red_across(app: &mut Tester) -> Result<usize, TestError> {
    let picture = app.screenshot()?;
    assert_eq!((picture.width, picture.height), (720, 480));
    let (pixels, _) = picture.pixels.as_chunks::<4>();
    let row = pixels.iter().take(picture.width as usize);
    Ok(row.filter(|pixel| pixel[0] > 200 && pixel[1] < 90).count())
}

#[test]
fn everything_grows_and_less_of_it_fits() -> Result<(), TestError> {
    let mut app = square(&[1.0, 1.25, 2.0, 0.5]);
    for (words, pixels) in [
        ("1 720 by 480", 40),
        ("1.25 576 by 384", 50),
        ("2 360 by 240", 80),
        ("0.5 1440 by 960", 20),
    ] {
        assert!(app.has(words), "{words}");
        assert_eq!(red_across(&mut app)?, pixels, "{words}");
        // The mouse has to find it at its new size.
        app.click("Square")?;
    }
    assert!(app.has("1 720 by 480"));
    Ok(())
}

#[test]
fn a_zoom_that_makes_no_sense_does_no_harm() -> Result<(), TestError> {
    let mut app = square(&[f32::NAN, 0.0, 1000.0]);
    assert!(app.has("1 720 by 480"));
    app.click("Square")?;
    assert!(app.has("0.25 2880 by 1920"));
    app.click("Square")?;
    assert!(app.has("5 144 by 96"));
    Ok(())
}

#[test]
fn every_window_has_its_own() -> Result<(), TestError> {
    let (mut open, mut zoom) = (true, 1.0);
    let mut app = Tester::new(move |ui| {
        let size = ui.window_size();
        ui.text(format!("Main {}", size.width));
        ui.window(Window::new("Other").size(400.0, 200.0), &mut open, |ui| {
            if ui.button("Larger").clicked() {
                zoom = 2.0;
            }
            ui.set_zoom(zoom);
            ui.text(format!("Other {}", ui.window_size().width));
        });
    });
    app.switch_to("Other")?;
    assert!(app.has("Other 400"));
    app.click("Larger")?;
    assert!(app.has("Other 200"));
    app.switch_to_main();
    assert!(app.has("Main 720"));
    Ok(())
}
