//! Uses other fonts than the built-in one, through the public API only.

use kroma::testing::{TestError, Tester};
use kroma::{FontError, Painter, Role, State, Style, Theme};

const WIDE: &[u8] = include_bytes!("../../kroma-text/fonts/test/KromaTestWideRegular.ttf");
const WIDE_ITALIC: &[u8] = include_bytes!("../../kroma-text/fonts/test/KromaTestWideItalic.ttf");

#[test]
fn one_control_can_have_its_own_font() -> Result<(), TestError> {
    let app = Tester::new(|ui| {
        for file in [WIDE, WIDE_ITALIC] {
            assert!(ui.add_font(file).is_ok());
        }
        let wide = Style::new().font("Kroma Test Wide").font_size(10.0);
        ui.text("normal").style(Style::new().font_size(10.0));
        ui.text("widely").style(wide.clone());
        ui.text("leaned").style(wide.italic(true));
    });
    assert!(app.area("normal")?.width < 40.0);
    assert_eq!(app.area("widely")?.width, 60.0);
    assert_eq!(app.area("leaned")?.width, 72.0);
    Ok(())
}

#[test]
fn a_font_added_later_replaces_the_one_used_until_then() -> Result<(), TestError> {
    let mut added = false;
    let mut app = Tester::new(move |ui| {
        ui.text("widely").style(Style::new().font_size(10.0));
        if ui.button("Add").clicked() {
            added = ui.add_font(WIDE).is_ok();
        }
        ui.text(format!("added: {added}"));
    })
    .theme(Theme::dark().font("Kroma Test Wide"));
    assert!(app.area("widely")?.width < 40.0);
    app.click("Add")?;
    assert!(app.has("added: true"));
    assert_eq!(app.area("widely")?.width, 60.0);
    Ok(())
}

#[test]
fn a_look_can_write_in_several_fonts() {
    let mut app = Tester::new(|ui| {
        for file in [WIDE, WIDE_ITALIC] {
            assert!(ui.add_font(file).is_ok());
        }
        ui.custom(Role::Image, "Sign")
            .size(200.0, 40.0)
            .draw(|paint: &mut Painter, _: &State| {
                let plain = paint.text_size("ab").width;
                paint.font("Kroma Test Wide", |paint| {
                    paint.lettered(10.0, 400.0, |paint| {
                        assert_eq!(paint.text_size("ab").width, 20.0);
                        paint.italic(|paint| assert_eq!(paint.text_size("ab").width, 24.0));
                    });
                });
                assert_eq!(paint.text_size("ab").width, plain);
            });
    });
    assert!(app.screenshot().is_ok());
}

#[test]
fn a_broken_font_is_reported_and_not_ignored() {
    let app = kroma::app("Broken").add_font(b"not a font");
    let error = app.run(|_| {}).expect_err("the font is broken");
    assert_eq!(error.downcast_ref(), Some(&FontError::NotAFont));
    assert!(error.to_string().contains("font file can't be read"));
}
