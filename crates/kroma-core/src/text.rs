//! What the rest of Kroma needs from a text engine, without naming one.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use crate::edit::{Page, TextLine};
use crate::geometry::Size;
use crate::hash::FastMap;

/// A piece of text and how it is set.
#[derive(Clone, Debug, PartialEq)]
pub struct TextSpec {
    /// The words.
    pub text: Rc<str>,
    /// Font family.
    pub family: Rc<str>,
    /// Size in logical pixels.
    pub size: f32,
    /// 400 is normal and 700 is bold.
    pub weight: f32,
    /// Whether the letters lean to the right.
    pub italic: bool,
}

/// Why a font could not be added.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum FontError {
    /// The file is damaged, or something else than a font.
    NotAFont,
    /// The file is packed for web pages, as WOFF or WOFF2.
    MadeForWebPages,
}

impl fmt::Display for FontError {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str(match self {
            Self::NotAFont => {
                "the font file can't be read: it is damaged, or not a TTF, OTF, TTC or OTC font"
            }
            Self::MadeForWebPages => {
                "the font file is a WOFF font for web pages: use its TTF or OTF version instead"
            }
        })
    }
}

impl std::error::Error for FontError {}

/// One letter shape at its place. Positions are physical pixels from the text's top left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    /// Which shape in the font.
    pub id: u32,
    /// Left to right.
    pub x: f32,
    /// Distance down to the line the letter stands on.
    pub y: f32,
}

/// Letters that share a font and a size.
#[derive(Clone, Debug, PartialEq)]
pub struct GlyphRun {
    /// The engine's own number for the font, with its weight and other settings.
    pub font: u32,
    /// Size in physical pixels.
    pub size: f32,
    /// The letters.
    pub glyphs: Vec<Glyph>,
}

/// Text that is broken into lines and ready to draw.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShapedText {
    /// Size in logical pixels.
    pub size: Size,
    /// The letters.
    pub runs: Vec<GlyphRun>,
}

/// The picture of one letter.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GlyphImage {
    /// Pixels from the letter's position to the left edge of the picture.
    pub left: i32,
    /// Pixels from the line the letter stands on up to the top edge of the picture.
    pub top: i32,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Whether `pixels` holds red, green, blue and opacity instead of opacity alone.
    pub colored: bool,
    /// The rows, top to bottom.
    pub pixels: Vec<u8>,
}

/// Turns words into letters, and letters into pictures.
pub trait TextEngine {
    /// Breaks text into lines no wider than `max_width` logical pixels.
    fn shape(&mut self, spec: &TextSpec, max_width: Option<f32>, scale: f32) -> ShapedText;

    /**
        Finds the letters of a text without line breaks, in logical pixels, so a caret can stand
        there. Lines get no wider than `max_width`, and without one there is a single line.
    */
    fn lines(&mut self, spec: &TextSpec, max_width: Option<f32>, scale: f32) -> Vec<TextLine>;

    /**
        Draws one letter. `shift` moves it right by a part of a pixel, from 0 up to 1. Letters
        with nothing to show, such as a space, give an empty picture.
    */
    fn draw(&mut self, font: u32, size: f32, glyph: u32, shift: f32) -> GlyphImage;

    /// Adds a font from the bytes of its file, and gives the family names it brought.
    fn add_font(&mut self, file: Vec<u8>) -> Result<Vec<String>, FontError>;

    /// The names of all font families that can be used, in alphabetical order.
    fn font_names(&mut self) -> Rc<[String]>;
}

#[derive(Clone, PartialEq)]
struct Key {
    spec: TextSpec,
    max_width: Option<f32>,
}

impl Eq for Key {}

impl Hash for Key {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.spec.text.hash(state);
        self.spec.family.hash(state);
        self.spec.size.to_bits().hash(state);
        self.spec.weight.to_bits().hash(state);
        self.spec.italic.hash(state);
        self.max_width.map(f32::to_bits).hash(state);
    }
}

struct Entry<T> {
    content: Rc<T>,
    last_used: u64,
}

type Entries<T> = FastMap<Key, Entry<T>>;

/// Remembers shaped text while it stays on screen.
#[derive(Default)]
pub(crate) struct TextCache {
    texts: Entries<ShapedText>,
    /// Only text fields need these. The first are for single paragraphs, the others for all of it.
    lines: Entries<Vec<TextLine>>,
    pages: Entries<Page>,
    frame: u64,
    scale: f32,
}

impl TextCache {
    /// Forgets everything, because other fonts may be the best ones now.
    pub fn clear(&mut self) {
        self.texts.clear();
        self.lines.clear();
        self.pages.clear();
    }

    /// Forgets text that the last frame didn't use, and all of it when the scale changes.
    pub fn begin_frame(&mut self, scale: f32) {
        if self.scale != scale {
            self.scale = scale;
            self.clear();
        }
        let last_frame = self.frame;
        self.texts.retain(|_, entry| entry.last_used >= last_frame);
        self.pages.retain(|_, entry| entry.last_used >= last_frame);
        // A paragraph lasts as long as a page with it, so typing measures only what it changes.
        self.lines.retain(|_, entry| {
            entry.last_used >= last_frame || Rc::strong_count(&entry.content) > 1
        });
        self.frame += 1;
    }

    pub fn shape(
        &mut self,
        engine: &mut dyn TextEngine,
        spec: &TextSpec,
        max_width: Option<f32>,
    ) -> Rc<ShapedText> {
        let scale = self.scale;
        remember(&mut self.texts, self.frame, spec, max_width, || {
            engine.shape(spec, max_width, scale)
        })
    }

    /**
        Puts the text of a field in rows. With a `max_width`, line breaks count, and long lines
        go on below. Without one, all of it is on a single line.
    */
    pub fn page(
        &mut self,
        engine: &mut dyn TextEngine,
        spec: &TextSpec,
        max_width: Option<f32>,
    ) -> Rc<Page> {
        let (scale, frame) = (self.scale, self.frame);
        let lines = &mut self.lines;
        remember(&mut self.pages, frame, spec, max_width, || {
            Page::new(&spec.text, max_width.is_some(), &mut |paragraph| {
                let spec = TextSpec {
                    text: paragraph.into(),
                    ..spec.clone()
                };
                remember(lines, frame, &spec, max_width, || {
                    engine.lines(&spec, max_width, scale)
                })
            })
        })
    }
}

/// Looks something up, or makes it if it isn't there.
fn remember<T>(
    entries: &mut Entries<T>,
    frame: u64,
    spec: &TextSpec,
    max_width: Option<f32>,
    make: impl FnOnce() -> T,
) -> Rc<T> {
    let key = Key {
        spec: spec.clone(),
        max_width,
    };
    let entry = entries.entry(key).or_insert_with(|| Entry {
        content: Rc::new(make()),
        last_used: frame,
    });
    entry.last_used = frame;
    entry.content.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Counting(usize);

    impl TextEngine for Counting {
        fn shape(&mut self, _: &TextSpec, _: Option<f32>, _: f32) -> ShapedText {
            self.0 += 1;
            ShapedText::default()
        }

        fn lines(&mut self, _: &TextSpec, _: Option<f32>, _: f32) -> Vec<TextLine> {
            Vec::new()
        }

        fn draw(&mut self, _: u32, _: f32, _: u32, _: f32) -> GlyphImage {
            GlyphImage::default()
        }

        fn add_font(&mut self, _: Vec<u8>) -> Result<Vec<String>, FontError> {
            Err(FontError::NotAFont)
        }

        fn font_names(&mut self) -> Rc<[String]> {
            Rc::default()
        }
    }

    fn spec(text: &str) -> TextSpec {
        TextSpec {
            text: text.into(),
            family: "Inter".into(),
            size: 14.0,
            weight: 400.0,
            italic: false,
        }
    }

    #[test]
    fn text_on_screen_is_shaped_once() {
        let (mut cache, mut engine) = (TextCache::default(), Counting::default());
        for _ in 0..5 {
            cache.begin_frame(1.0);
            cache.shape(&mut engine, &spec("Hello"), None);
        }
        assert_eq!(engine.0, 1);
    }

    #[test]
    fn unused_text_and_old_scales_are_dropped() {
        let (mut cache, mut engine) = (TextCache::default(), Counting::default());
        cache.begin_frame(1.0);
        cache.shape(&mut engine, &spec("Hello"), None);
        cache.begin_frame(1.0);
        cache.begin_frame(1.0);
        assert!(cache.texts.is_empty());
        cache.shape(&mut engine, &spec("Hello"), None);
        cache.begin_frame(2.0);
        assert!(cache.texts.is_empty());
    }
}
