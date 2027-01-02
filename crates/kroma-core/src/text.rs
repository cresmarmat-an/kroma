//! What the rest of Kroma needs from a text engine, without naming one.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::ops::Range;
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
    /// Whether signs such as => may join into one, if the font can do that.
    pub joined: bool,
    /// Parts that are set in another way. Where two overlap, the later one counts.
    pub pieces: Rc<[Piece]>,
}

/// A part of a text that is set in its own way. Whatever it doesn't say is as in the rest.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Piece {
    /// The part, in bytes. It starts and ends between two letters.
    pub bytes: Range<usize>,
    /// Font family.
    pub family: Option<Rc<str>>,
    /// Size in logical pixels.
    pub size: Option<f32>,
    /// 400 is normal and 700 is bold.
    pub weight: Option<f32>,
    /// Whether the letters lean to the right.
    pub italic: Option<bool>,
    /// Whether signs such as => may join into one.
    pub joined: Option<bool>,
}

impl TextSpec {
    /// Whether another text has the same fonts and pieces, whatever it says.
    fn is_set_like(&self, other: &Self) -> bool {
        self.size == other.size
            && self.weight == other.weight
            && self.italic == other.italic
            && self.joined == other.joined
            && self.family == other.family
            && self.pieces == other.pieces
    }

    /// The pieces as a part of the text sees them. Every piece keeps its number.
    fn pieces_in(&self, bytes: &Range<usize>) -> Rc<[Piece]> {
        if self.pieces.is_empty() {
            return self.pieces.clone();
        }
        let inside = |at: usize| at.clamp(bytes.start, bytes.end) - bytes.start;
        let pieces = self.pieces.iter().map(|piece| Piece {
            bytes: inside(piece.bytes.start)..inside(piece.bytes.end),
            ..piece.clone()
        });
        pieces.collect()
    }

    /// The pieces for one letter that stands for an empty line. Its line break has their styles.
    fn pieces_at(&self, place: usize) -> Rc<[Piece]> {
        let pieces = self.pieces.iter().map(|piece| Piece {
            bytes: 0..usize::from(piece.bytes.contains(&place)),
            ..piece.clone()
        });
        pieces.collect()
    }

    /// The same letters, but only a part of the text.
    pub(crate) fn part(&self, bytes: Range<usize>) -> Self {
        Self {
            text: self.text.get(bytes.clone()).unwrap_or_default().into(),
            pieces: self.pieces_in(&bytes),
            ..self.clone()
        }
    }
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
    /// Which piece of the text they are in, if they are in one.
    pub piece: Option<usize>,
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

#[derive(Clone)]
struct Key {
    spec: TextSpec,
    max_width: Option<f32>,
}

impl PartialEq for Key {
    fn eq(&self, other: &Self) -> bool {
        // A long text is mostly the very same one as before, and then nobody has to read it.
        let (one, two) = (&self.spec, &other.spec);
        self.max_width == other.max_width
            && one.is_set_like(two)
            && (Rc::ptr_eq(&one.text, &two.text) || one.text == two.text)
    }
}

impl Eq for Key {}

/// How many bytes at each end of a text count for finding it again.
const HASHED_END: usize = 64;

impl Hash for Key {
    fn hash<H: Hasher>(&self, state: &mut H) {
        /*
            Reading all of a long text for every lookup would take longer than drawing it. Its
            length and its ends tell most texts apart, and the rest is found by comparing them.
        */
        let text = self.spec.text.as_bytes();
        text.len().hash(state);
        text[..text.len().min(HASHED_END)].hash(state);
        text[text.len().saturating_sub(HASHED_END)..].hash(state);
        self.spec.family.hash(state);
        self.spec.size.to_bits().hash(state);
        self.spec.weight.to_bits().hash(state);
        self.spec.italic.hash(state);
        self.spec.joined.hash(state);
        self.spec.pieces.len().hash(state);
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
        let mut measure = |paragraph: &str, bytes: Range<usize>| {
            let spec = TextSpec {
                text: paragraph.into(),
                pieces: if bytes.is_empty() && !spec.pieces.is_empty() {
                    spec.pieces_at(bytes.start)
                } else {
                    spec.pieces_in(&bytes)
                },
                ..spec.clone()
            };
            let mut measured = |width| {
                remember(lines, frame, &spec, width, || {
                    engine.lines(&spec, width, scale)
                })
            };
            // A line with enough room is the same in any width, so another width costs nothing.
            let whole = measured(None);
            match max_width {
                Some(width) if whole.iter().any(|line| line.width() > width) => measured(max_width),
                _ => whole,
            }
        };
        let older = max_width
            .filter(|_| {
                spec.text.len() > LONG
                    && spec.pieces.is_empty()
                    && !self.pages.contains_key(&key(spec, max_width))
            })
            .and_then(|_| similar(&self.pages, spec, max_width));
        remember(&mut self.pages, frame, spec, max_width, || match older {
            Some((text, page)) => page.changed(&text, &spec.text, &mut measure),
            None => Page::new(&spec.text, max_width.is_some(), &mut measure),
        })
    }

    /**
        How many bytes of a text to show before a [`CUT`], so both fit on one line. Nothing if all
        of the text fits. `slack` is how much too wide it may be.
    */
    pub fn fitting(
        &mut self,
        engine: &mut dyn TextEngine,
        spec: &TextSpec,
        width: f32,
        slack: f32,
    ) -> Option<usize> {
        let page = self.page(engine, spec, None);
        if page.width() <= width + slack {
            return None;
        }
        let sign = TextSpec {
            text: CUT.into(),
            pieces: Rc::default(),
            ..spec.clone()
        };
        let room = width - self.shape(engine, &sign, None).size.width;
        let shown = spec.text.get(..page.fitting(room)).unwrap_or_default();
        Some(shown.trim_end().len())
    }
}

/// Stands for the part of a text that doesn't fit.
pub(crate) const CUT: &str = "…";

/// Texts with more bytes than this are worth comparing with what they were before.
const LONG: usize = 1024;

fn key(spec: &TextSpec, max_width: Option<f32>) -> Key {
    Key {
        spec: spec.clone(),
        max_width,
    }
}

/// The page of a text that is probably an older version of this one.
fn similar(
    pages: &Entries<Page>,
    spec: &TextSpec,
    max_width: Option<f32>,
) -> Option<(Rc<str>, Rc<Page>)> {
    pages
        .iter()
        .filter(|(key, _)| key.max_width == max_width && key.spec.is_set_like(spec))
        .min_by_key(|(key, _)| key.spec.text.len().abs_diff(spec.text.len()))
        .map(|(key, entry)| (key.spec.text.clone(), entry.content.clone()))
}

/// Looks something up, or makes it if it isn't there.
fn remember<T>(
    entries: &mut Entries<T>,
    frame: u64,
    spec: &TextSpec,
    max_width: Option<f32>,
    make: impl FnOnce() -> T,
) -> Rc<T> {
    let entry = entries
        .entry(key(spec, max_width))
        .or_insert_with(|| Entry {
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
            joined: true,
            pieces: Rc::default(),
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
