//! Adds fonts whose letters are plain blocks of known sizes, and measures what Kroma makes of them.

use kroma_core::text::{FontError, TextEngine, TextSpec};
use kroma_core::theme::BUILT_IN_FONT;
use kroma_text::Text;

const WIDE: &[u8] = include_bytes!("../fonts/test/KromaTestWideRegular.ttf");
const WIDE_ITALIC: &[u8] = include_bytes!("../fonts/test/KromaTestWideItalic.ttf");
const FEW: &[u8] = include_bytes!("../fonts/test/KromaTestFewRegular.ttf");
const VARY: &[u8] = include_bytes!("../fonts/test/KromaTestVaryRegular.ttf");

fn with(files: &[&[u8]]) -> Text {
    let mut text = Text::new();
    for file in files {
        assert_eq!(text.add_font(file.to_vec()).map(|names| names.len()), Ok(1));
    }
    text
}

fn spec(family: &str, text: &str) -> TextSpec {
    TextSpec {
        text: text.into(),
        family: family.into(),
        size: 10.0,
        weight: 400.0,
        italic: false,
        joined: true,
        pieces: Default::default(),
    }
}

fn width(text: &mut Text, spec: &TextSpec) -> f32 {
    text.shape(spec, None, 1.0).size.width
}

#[test]
fn an_added_font_is_used_by_its_name() {
    let mut text = Text::new();
    let names = text.add_font(WIDE.to_vec());
    assert_eq!(names, Ok(vec!["Kroma Test Wide".to_owned()]));
    assert_eq!(width(&mut text, &spec("Kroma Test Wide", "abc")), 30.0);
}

#[test]
fn italics_come_from_the_font_if_it_has_them() {
    let mut text = with(&[WIDE, WIDE_ITALIC]);
    let upright = spec("Kroma Test Wide", "abc");
    let italic = TextSpec {
        italic: true,
        ..upright.clone()
    };
    assert_eq!(width(&mut text, &upright), 30.0);
    assert_eq!(width(&mut text, &italic), 36.0);
}

#[test]
fn a_font_without_italics_is_leaned_to_the_right() {
    let mut text = with(&[FEW]);
    let upright = TextSpec {
        size: 40.0,
        ..spec("Kroma Test Few", "a")
    };
    let italic = TextSpec {
        italic: true,
        ..upright.clone()
    };
    let mut picture = |spec: &TextSpec| {
        let run = text.shape(spec, None, 1.0).runs.remove(0);
        text.draw(run.font, run.size, run.glyphs[0].id, 0.0)
    };
    let (upright, italic) = (picture(&upright), picture(&italic));
    assert!(italic.width > upright.width);
    let start = |row: &[u8]| row.iter().position(|&opacity| opacity > 128);
    let mut rows = italic.pixels.chunks(italic.width as usize);
    let top = rows.nth(1).and_then(start);
    let bottom = rows.nth_back(1).and_then(start);
    assert!(
        top > bottom,
        "the top starts at {top:?}, the bottom at {bottom:?}"
    );
}

#[test]
fn a_variable_font_takes_any_weight() {
    let mut text = with(&[VARY]);
    let mut wide = |weight| {
        let spec = TextSpec {
            weight,
            ..spec("Kroma Test Vary", "ab")
        };
        width(&mut text, &spec)
    };
    assert_eq!([wide(400.0), wide(650.0), wide(900.0)], [10.0, 13.0, 16.0]);
}

#[test]
fn letters_a_font_lacks_come_from_another() {
    let mut text = with(&[FEW]);
    let shaped = text.shape(&spec("Kroma Test Few", "acb"), None, 1.0);
    let fonts: Vec<_> = shaped.runs.iter().map(|run| run.font).collect();
    assert_eq!(fonts.len(), 3);
    assert_eq!(fonts[0], fonts[2]);
    assert_ne!(fonts[0], fonts[1]);
}

#[test]
fn a_damaged_file_never_ends_the_app() {
    for length in (0..VARY.len()).step_by(61) {
        let mut text = Text::new();
        if let Ok(names) = text.add_font(VARY[..length].to_vec()) {
            let shaped = text.shape(&spec(&names[0], "ab"), None, 1.0);
            for run in shaped.runs {
                text.draw(run.font, run.size, run.glyphs[0].id, 0.0);
            }
        }
    }
    let error = Text::new().add_font(Vec::new());
    assert_eq!(error, Err(FontError::NotAFont));
}

#[test]
fn all_fonts_are_listed_once_and_in_order() {
    let mut text = with(&[WIDE, WIDE, WIDE_ITALIC, FEW]);
    let names = text.font_names();
    for name in [BUILT_IN_FONT, "Kroma Test Few", "Kroma Test Wide"] {
        let count = names.iter().filter(|listed| *listed == name).count();
        assert_eq!(count, 1, "{name}");
    }
    assert!(names.is_sorted_by_key(|name| name.to_lowercase()));
    // A font that comes later is in the next list.
    assert!(text.add_font(VARY.to_vec()).is_ok());
    let names = text.font_names();
    assert!(names.iter().any(|name| name == "Kroma Test Vary"));
}
