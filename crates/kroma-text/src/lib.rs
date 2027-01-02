//! Text for Kroma. The crates that do the hard parts are only named in here.

mod faces;
mod fonts;
mod tabs;

use std::borrow::Cow;
use std::rc::Rc;

use kroma_core::edit::{Cluster, TextLine};
use kroma_core::geometry::Size;
use kroma_core::text::{FontError, Glyph, GlyphImage, GlyphRun, ShapedText, TextEngine, TextSpec};
use parley::layout::{Layout, PositionedLayoutItem};
use parley::setting::Tag;
use parley::style::{FontFamily, FontFeature, FontFeatures, FontStyle, FontWeight, StyleProperty};
use parley::{LayoutContext, LineHeight};
use swash::scale::image::Content;
use swash::scale::{Render, ScaleContext, Source, StrikeWith};
use swash::zeno::{Format, Vector};

use faces::Faces;
use fonts::Fonts;
use tabs::Tabs;

/// Lines are this much taller than the letters.
const LINE_HEIGHT: f32 = 1.4;

/// The letter every font uses for "I don't have this one".
const MISSING_GLYPH: u32 = 0;

/// The text engine Kroma uses unless told otherwise.
pub struct Text {
    fonts: Fonts,
    layouts: LayoutContext<Mark>,
    scaler: ScaleContext,
    faces: Faces,
    /// The last text whose lines were asked for. Mostly it is asked for in two widths in a row.
    last: Option<Shaped>,
}

/// Says which piece of a text letters are in: 0 for none, and otherwise its number plus 1.
type Mark = usize;

/// Letters that are shaped, and can be broken into lines of any width.
struct Shaped {
    spec: TextSpec,
    scale: f32,
    layout: Layout<Mark>,
}

impl Default for Text {
    fn default() -> Self {
        Self::new()
    }
}

impl Text {
    /// Starts with the built-in font. The computer's own fonts are only looked up when needed.
    pub fn new() -> Self {
        Self {
            fonts: Fonts::new(),
            layouts: LayoutContext::new(),
            scaler: ScaleContext::new(),
            faces: Faces::default(),
            last: None,
        }
    }

    fn layout(&mut self, spec: &TextSpec, max_width: Option<f32>, scale: f32) -> Layout<Mark> {
        let text = tabs::as_spaces(&spec.text);
        let mut tabs = Tabs::new();
        if matches!(text, Cow::Owned(_)) {
            // Where a tab ends depends on how wide everything before it is.
            let mut layout = self.shape_letters(spec, &text, &tabs, scale);
            break_lines(&mut layout, None, scale);
            tabs = tabs::measure(&spec.text, &layout, scale);
        }
        let mut layout = self.shape_letters(spec, &text, &tabs, scale);
        break_lines(&mut layout, max_width, scale);
        layout
    }

    /// Finds the letters of a text, which has no lines yet.
    fn shape_letters(
        &mut self,
        spec: &TextSpec,
        text: &str,
        tabs: &Tabs,
        scale: f32,
    ) -> Layout<Mark> {
        let families = Fonts::families(&spec.family);
        let mut builder = self
            .layouts
            .ranged_builder(&mut self.fonts.context, text, scale, true);
        builder.push_default(FontFamily::List(Cow::Borrowed(&families)));
        builder.push_default(StyleProperty::FontSize(spec.size));
        builder.push_default(StyleProperty::FontWeight(FontWeight::new(spec.weight)));
        if spec.italic {
            builder.push_default(StyleProperty::FontStyle(FontStyle::Italic));
        }
        if !spec.joined {
            builder.push_default(letters_joined(false));
        }
        builder.push_default(LineHeight::FontSizeRelative(LINE_HEIGHT));
        for (number, piece) in spec.pieces.iter().enumerate() {
            let bytes = piece.bytes.clone();
            if bytes.is_empty() {
                continue;
            }
            builder.push(StyleProperty::Brush(number + 1), bytes.clone());
            if let Some(family) = &piece.family {
                let families = Fonts::families(family).to_vec();
                builder.push(FontFamily::List(families.into()), bytes.clone());
            }
            if let Some(size) = piece.size {
                builder.push(StyleProperty::FontSize(size), bytes.clone());
            }
            if let Some(weight) = piece.weight {
                let weight = StyleProperty::FontWeight(FontWeight::new(weight));
                builder.push(weight, bytes.clone());
            }
            if let Some(italic) = piece.italic {
                let style = if italic {
                    FontStyle::Italic
                } else {
                    FontStyle::Normal
                };
                builder.push(StyleProperty::FontStyle(style), bytes.clone());
            }
            if let Some(joined) = piece.joined {
                builder.push(letters_joined(joined), bytes);
            }
        }
        for (bytes, wider) in tabs {
            builder.push(StyleProperty::LetterSpacing(*wider), bytes.clone());
        }
        builder.build(text)
    }

    /// Lays text out, with help from the computer's own fonts if the known ones aren't enough.
    fn layout_with_all_fonts(
        &mut self,
        spec: &TextSpec,
        max_width: Option<f32>,
        scale: f32,
    ) -> Layout<Mark> {
        let layout = self.layout(spec, max_width, scale);
        if !self.needs_system_fonts(spec, &layout) {
            return layout;
        }
        self.fonts.look_up_system();
        self.layout(spec, max_width, scale)
    }

    /// Whether the fonts known so far can't do what the text asks for.
    fn needs_system_fonts(&mut self, spec: &TextSpec, layout: &Layout<Mark>) -> bool {
        if self.fonts.knows_system() {
            return false;
        }
        let families = spec.pieces.iter().filter_map(|piece| piece.family.as_ref());
        for family in families.chain([&spec.family]) {
            if !self.fonts.knows(family) {
                return true;
            }
        }
        let has_missing = |run: parley::layout::Run<Mark>| {
            run.clusters()
                .flat_map(|cluster| cluster.glyphs())
                .any(|glyph| glyph.id == MISSING_GLYPH)
        };
        layout.lines().flat_map(|line| line.runs()).any(has_missing)
    }
}

fn break_lines(layout: &mut Layout<Mark>, max_width: Option<f32>, scale: f32) {
    layout.break_all_lines(max_width.map(|width| width * scale));
}

impl TextEngine for Text {
    fn add_font(&mut self, file: Vec<u8>) -> Result<Vec<String>, FontError> {
        self.last = None;
        self.fonts.add(file)
    }

    fn font_names(&mut self) -> Rc<[String]> {
        self.fonts.names()
    }

    fn shape(&mut self, spec: &TextSpec, max_width: Option<f32>, scale: f32) -> ShapedText {
        let layout = self.layout_with_all_fonts(spec, max_width, scale);
        let mut runs = Vec::new();
        for item in layout.lines().flat_map(|line| line.items()) {
            let PositionedLayoutItem::GlyphRun(run) = item else {
                continue;
            };
            let glyphs = run.positioned_glyphs();
            runs.push(GlyphRun {
                font: self.faces.number(run.run()),
                size: run.run().font_size(),
                piece: run.style().brush.checked_sub(1),
                glyphs: glyphs
                    .map(|glyph| Glyph {
                        id: glyph.id,
                        x: glyph.x,
                        y: glyph.y,
                    })
                    .collect(),
            });
        }
        // Rounded up to whole pixels, or a box as wide as its text could wrap it by accident.
        let whole = |length: f32| length.ceil() / scale;
        ShapedText {
            size: Size::new(whole(layout.width()), whole(layout.height())),
            runs,
        }
    }

    fn lines(&mut self, spec: &TextSpec, max_width: Option<f32>, scale: f32) -> Vec<TextLine> {
        let last = self.last.take();
        let known = last.filter(|last| last.spec == *spec && last.scale == scale);
        let layout = if let Some(Shaped { mut layout, .. }) = known {
            break_lines(&mut layout, max_width, scale);
            layout
        } else {
            self.layout_with_all_fonts(spec, max_width, scale)
        };
        let line_of = |line: parley::layout::Line<Mark>| {
            let mut x = 0.0;
            let clusters = line.runs().flat_map(|run| run.visual_clusters());
            let clusters = clusters.map(|cluster| {
                let (left, width) = (x, cluster.advance() / scale);
                x += width;
                Cluster {
                    bytes: cluster.text_range(),
                    x: left,
                    width,
                    backwards: cluster.is_rtl(),
                    starts_word: cluster.is_word_boundary(),
                }
            });
            TextLine {
                clusters: clusters.collect(),
                height: line.metrics().line_height / scale,
                baseline: (line.metrics().baseline - line.metrics().block_min_coord) / scale,
            }
        };
        let lines = layout.lines().map(line_of).collect();
        self.last = Some(Shaped {
            spec: spec.clone(),
            scale,
            layout,
        });
        lines
    }

    fn draw(&mut self, font: u32, size: f32, glyph: u32, shift: f32) -> GlyphImage {
        let Some(face) = self.faces.get(font) else {
            return GlyphImage::default();
        };
        let mut scaler = self
            .scaler
            .builder(face.font())
            .size(size)
            .hint(true)
            .normalized_coords(face.weights())
            .build();
        // Fonts have at most 65,535 glyphs, so the number always fits.
        let glyph = glyph as u16;
        let sources = [
            Source::ColorOutline(0),
            Source::ColorBitmap(StrikeWith::BestFit),
            Source::Outline,
        ];
        let image = Render::new(&sources)
            .format(Format::Alpha)
            .offset(Vector::new(shift, 0.0))
            .embolden(face.embolden(size))
            .transform(face.slant())
            .render(&mut scaler, glyph);
        image.map_or_else(GlyphImage::default, |image| GlyphImage {
            left: image.placement.left,
            top: image.placement.top,
            width: image.placement.width,
            height: image.placement.height,
            colored: image.content == Content::Color,
            pixels: image.data,
        })
    }
}

/// What fonts use to join letters that may also stand alone.
const JOINING: [&[u8; 4]; 3] = [b"liga", b"clig", b"calt"];

fn letters_joined(joined: bool) -> StyleProperty<'static, Mark> {
    let feature = |name| FontFeature::new(Tag::new(name), joined.into());
    let features: Vec<_> = JOINING.into_iter().map(feature).collect();
    StyleProperty::FontFeatures(FontFeatures::List(features.into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use kroma_core::text::Piece;
    use kroma_core::theme::{BUILT_IN_FONT, MONOSPACE_FONT};

    fn spec(text: &str) -> TextSpec {
        TextSpec {
            text: text.into(),
            family: BUILT_IN_FONT.into(),
            size: 16.0,
            weight: 400.0,
            italic: false,
            joined: true,
            pieces: Rc::default(),
        }
    }

    fn glyphs(shaped: &ShapedText) -> Vec<Glyph> {
        shaped
            .runs
            .iter()
            .flat_map(|run| run.glyphs.clone())
            .collect()
    }

    #[test]
    fn one_letter_becomes_one_picture() {
        let mut text = Text::new();
        let shaped = text.shape(&spec("H"), None, 1.0);
        let run = &shaped.runs[0];
        let image = text.draw(run.font, run.size, run.glyphs[0].id, 0.0);
        assert_eq!(image.pixels.len(), (image.width * image.height) as usize);
        assert!(!image.colored);
        assert!(image.pixels.iter().any(|&opacity| opacity > 200));
    }

    #[test]
    fn letters_stand_on_whole_pixels() {
        let shaped = Text::new().shape(&spec("Sharp\ntext"), None, 1.25);
        assert!(glyphs(&shaped).iter().all(|glyph| glyph.y.fract() == 0.0));
    }

    #[test]
    fn narrow_text_wraps() {
        let mut text = Text::new();
        let one_line = text.shape(&spec("several words in a row"), None, 1.0);
        let wrapped = text.shape(&spec("several words in a row"), Some(80.0), 1.0);
        assert!(wrapped.size.width <= 80.0);
        assert!(wrapped.size.height > one_line.size.height * 1.9);
    }

    #[test]
    fn a_box_as_wide_as_its_text_keeps_one_line() {
        let mut text = Text::new();
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let natural = text.shape(&spec("Add one more"), None, scale);
            let boxed = text.shape(&spec("Add one more"), Some(natural.size.width), scale);
            assert_eq!(natural.size, boxed.size, "at scale {scale}");
        }
    }

    #[test]
    fn scale_changes_pixels_and_not_the_layout() {
        let mut text = Text::new();
        let normal = text.shape(&spec("Hello"), None, 1.0);
        let double = text.shape(&spec("Hello"), None, 2.0);
        assert_eq!(double.runs[0].size, normal.runs[0].size * 2.0);
        assert!((double.size.width - normal.size.width).abs() <= 1.0);
    }

    #[test]
    fn bold_is_a_face_of_its_own() {
        let mut text = Text::new();
        let normal = text.shape(&spec("Bold"), None, 1.0);
        let bold = text.shape(
            &TextSpec {
                weight: 700.0,
                ..spec("Bold")
            },
            None,
            1.0,
        );
        assert_ne!(normal.runs[0].font, bold.runs[0].font);
        assert!(bold.size.width > normal.size.width);
    }

    #[test]
    fn empty_text_has_a_line_but_no_letters() {
        let shaped = Text::new().shape(&spec(""), None, 1.0);
        assert!(glyphs(&shaped).is_empty());
        assert_eq!(shaped.size.width, 0.0);
    }

    #[test]
    fn a_line_knows_where_its_letters_are() {
        let mut text = Text::new();
        for scale in [1.0, 1.5] {
            let line = &text.lines(&spec("Hi, e\u{301}👩‍🚀!"), None, scale)[0];
            let bytes: Vec<_> = line
                .clusters
                .iter()
                .map(|cluster| cluster.bytes.clone())
                .collect();
            // An accent and an astronaut are one step for the caret each.
            assert_eq!(bytes, [0..1, 1..2, 2..3, 3..4, 4..7, 7..18, 18..19]);
            let words = line.clusters.iter().filter(|cluster| cluster.starts_word);
            let words: Vec<_> = words.map(|cluster| cluster.bytes.start).collect();
            assert_eq!(words[..4], [0, 2, 3, 4]);
            let shaped = text.shape(&spec("Hi, e\u{301}👩‍🚀!"), None, scale);
            assert!((line.width() - shaped.size.width).abs() < 1.0);
            assert!((line.height - shaped.size.height).abs() < 1.0);
        }
    }

    #[test]
    fn a_tab_reaches_to_the_next_stop_and_shows_nothing() {
        let mut text = Text::new();
        let code = |words: &str| TextSpec {
            family: MONOSPACE_FONT.into(),
            ..spec(words)
        };
        for scale in [1.0, 1.25, 2.0] {
            let letter = text.lines(&code("x"), None, scale)[0].width();
            let words = "\tif\n\t\ty\tz\nab\tc\nabcd\te";
            let lines = text.lines(&code(words), None, scale);
            let column = |line: usize, cluster: usize| {
                let x = lines[line].clusters[cluster].x / letter;
                assert!((x - x.round()).abs() < 0.02, "{x} at scale {scale}");
                x.round()
            };
            assert_eq!(column(0, 1), 4.0);
            assert_eq!([column(1, 1), column(1, 2), column(1, 4)], [4.0, 8.0, 12.0]);
            assert_eq!(column(2, 3), 4.0);
            assert_eq!(column(3, 5), 8.0);
            let shaped = text.shape(&code(words), None, scale);
            let missing = glyphs(&shaped)
                .iter()
                .any(|glyph| glyph.id == MISSING_GLYPH);
            assert!(!missing, "a tab was drawn as a box");
        }
    }

    #[test]
    fn a_tab_keeps_its_width_when_lines_wrap_and_in_other_fonts() {
        let mut text = Text::new();
        let wide = text.lines(&spec("ab\tcd"), None, 1.0)[0].width();
        let space = text.lines(&spec(" "), None, 1.0)[0].width();
        let letters = text.lines(&spec("cd"), None, 1.0)[0].width();
        let stops = (wide - letters) / (space * 4.0);
        assert!((stops - stops.round()).abs() < 0.02, "{stops}");
        for words in ["i\ti", "ill\ti", "illi\ti", "Bold\ti", "Bolder\ti"] {
            let line = &text.lines(&spec(words), None, 1.0)[0];
            let tab = &line.clusters[line.clusters.len() - 2];
            assert!(
                tab.width > space * 0.97,
                "{words:?} has a tab of {}",
                tab.width
            );
        }
        let wrapped = text.lines(&spec("ab\tcd ef gh"), Some(wide + 2.0), 1.0);
        assert!(wrapped.len() > 1);
        assert_eq!(wrapped[0].clusters[3].x, wide - letters);
        assert!(!text.fonts.knows_system(), "a tab needs no other font");
    }

    #[test]
    fn lines_in_another_width_are_the_same_as_asked_for_first() {
        let words = spec("several words in a row, and שלום among them");
        let widths = [None, Some(80.0), Some(300.0), Some(31.0), None];
        let mut text = Text::new();
        for width in widths {
            let fresh = Text::new().lines(&words, width, 1.25);
            assert_eq!(text.lines(&words, width, 1.25), fresh, "{width:?}");
        }
    }

    #[test]
    fn text_read_from_the_right_is_listed_as_it_shows() {
        let line = &Text::new().lines(&spec("aאב"), None, 1.0)[0];
        let starts: Vec<_> = line
            .clusters
            .iter()
            .map(|cluster| cluster.bytes.start)
            .collect();
        assert_eq!(starts, [0, 3, 1]);
        assert!(line.clusters[1].backwards);
    }

    #[test]
    fn an_empty_field_is_as_high_as_a_full_one() {
        let mut text = Text::new();
        let full = text.shape(&spec("Agj"), None, 1.0);
        assert_eq!(
            text.shape(&spec(""), None, 1.0).size.height,
            full.size.height
        );
    }

    #[test]
    fn plain_text_never_searches_the_computer_for_fonts() {
        let mut text = Text::new();
        text.shape(&spec("Volume: 50 %"), None, 1.0);
        assert!(!text.fonts.knows_system());
        text.shape(&spec("日本"), None, 1.0);
        assert!(text.fonts.knows_system());
    }

    #[test]
    fn unknown_fonts_and_broken_files_do_no_harm() {
        let mut text = Text::new();
        assert_eq!(
            text.add_font(b"not a font".to_vec()),
            Err(FontError::NotAFont)
        );
        assert_eq!(
            text.add_font(b"wOF2 and more".to_vec()),
            Err(FontError::MadeForWebPages)
        );
        let unknown = TextSpec {
            family: "No Such Font".into(),
            ..spec("Still here")
        };
        assert!(!glyphs(&text.shape(&unknown, None, 1.0)).is_empty());
        assert_eq!(text.draw(999, 16.0, 1, 0.0), GlyphImage::default());
    }

    #[test]
    fn signs_join_only_where_they_may() {
        let mut text = Text::new();
        let mut signs = |spec: &TextSpec| {
            let shaped = text.shape(spec, None, 1.0);
            glyphs(&shaped)
                .iter()
                .map(|glyph| glyph.id)
                .collect::<Vec<_>>()
        };
        let joined = spec("a -> b -> c");
        let apart = TextSpec {
            joined: false,
            ..joined.clone()
        };
        let (with, without) = (signs(&joined), signs(&apart));
        assert_ne!(with, without, "the built-in font draws an arrow");
        // Only the first arrow is kept apart.
        let half = TextSpec {
            pieces: Rc::new([Piece {
                bytes: 0..5,
                joined: Some(false),
                ..Piece::default()
            }]),
            ..joined
        };
        let mixed = signs(&half);
        assert_eq!(mixed[..4], without[..4]);
        assert_eq!(mixed.last_chunk::<3>(), with.last_chunk::<3>());
        assert_ne!(mixed, without);
    }
}
