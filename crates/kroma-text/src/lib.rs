//! Text for Kroma. The crates that do the hard parts are only named in here.

mod faces;

use std::borrow::Cow;

use kroma_core::edit::{Cluster, TextLine};
use kroma_core::geometry::Size;
use kroma_core::text::{Glyph, GlyphImage, GlyphRun, ShapedText, TextEngine, TextSpec};
use kroma_core::theme::{BUILT_IN_FONT, SYSTEM_FONT};
use parley::fontique::{Blob, Collection, CollectionOptions, SourceCache};
use parley::layout::{Layout, PositionedLayoutItem};
use parley::style::{FontFamily, FontFamilyName, FontWeight, GenericFamily, StyleProperty};
use parley::{FontContext, LayoutContext, LineHeight};
use swash::scale::image::Content;
use swash::scale::{Render, ScaleContext, Source, StrikeWith};
use swash::zeno::{Format, Vector};

use faces::Faces;

const BUILT_IN_FONT_FILE: &[u8] = include_bytes!("../fonts/Inter.ttf");

/// Lines are this much taller than the letters.
const LINE_HEIGHT: f32 = 1.4;

/// The letter every font uses for "I don't have this one".
const MISSING_GLYPH: u32 = 0;

/// The text engine Kroma uses unless told otherwise.
pub struct Text {
    fonts: FontContext,
    layouts: LayoutContext<()>,
    scaler: ScaleContext,
    faces: Faces,
    knows_system_fonts: bool,
}

impl Default for Text {
    fn default() -> Self {
        Self::new()
    }
}

impl Text {
    /// Starts with the built-in font. The computer's own fonts are only looked up when needed.
    pub fn new() -> Self {
        let options = CollectionOptions {
            shared: false,
            system_fonts: false,
        };
        let mut collection = Collection::new(options);
        collection.register_fonts(Blob::from(BUILT_IN_FONT_FILE.to_vec()), None);
        Self {
            fonts: FontContext {
                collection,
                source_cache: SourceCache::default(),
            },
            layouts: LayoutContext::new(),
            scaler: ScaleContext::new(),
            faces: Faces::default(),
            knows_system_fonts: false,
        }
    }

    /// Adds a font from the bytes of its file. Returns the family names it brought.
    pub fn add_font(&mut self, file: Vec<u8>) -> Vec<String> {
        let families = self.fonts.collection.register_fonts(Blob::from(file), None);
        let name = |id| self.fonts.collection.family_name(id).map(str::to_owned);
        families
            .into_iter()
            .map(|(id, _)| id)
            .filter_map(name)
            .collect()
    }

    fn layout(&mut self, spec: &TextSpec, max_width: Option<f32>, scale: f32) -> Layout<()> {
        let chosen = match &*spec.family {
            SYSTEM_FONT => FontFamilyName::Generic(GenericFamily::SystemUi),
            name => FontFamilyName::Named(Cow::Borrowed(name)),
        };
        let families = [
            chosen,
            FontFamilyName::Named(Cow::Borrowed(BUILT_IN_FONT)),
            FontFamilyName::Generic(GenericFamily::SansSerif),
            FontFamilyName::Generic(GenericFamily::Emoji),
        ];
        let mut builder = self
            .layouts
            .ranged_builder(&mut self.fonts, &spec.text, scale, true);
        builder.push_default(FontFamily::List(Cow::Borrowed(&families)));
        builder.push_default(StyleProperty::FontSize(spec.size));
        builder.push_default(StyleProperty::FontWeight(FontWeight::new(spec.weight)));
        builder.push_default(LineHeight::FontSizeRelative(LINE_HEIGHT));
        let mut layout = builder.build(&*spec.text);
        layout.break_all_lines(max_width.map(|width| width * scale));
        layout
    }

    /// Lays text out, with help from the computer's own fonts if the known ones aren't enough.
    fn layout_with_all_fonts(
        &mut self,
        spec: &TextSpec,
        max_width: Option<f32>,
        scale: f32,
    ) -> Layout<()> {
        let layout = self.layout(spec, max_width, scale);
        if !self.needs_system_fonts(spec, &layout) {
            return layout;
        }
        self.fonts.collection.load_system_fonts();
        self.knows_system_fonts = true;
        self.layout(spec, max_width, scale)
    }

    /// Whether the fonts known so far can't do what the text asks for.
    fn needs_system_fonts(&mut self, spec: &TextSpec, layout: &Layout<()>) -> bool {
        if self.knows_system_fonts {
            return false;
        }
        let known = self.fonts.collection.family_id(&spec.family).is_some();
        let has_missing = |run: parley::layout::Run<()>| {
            run.clusters()
                .flat_map(|cluster| cluster.glyphs())
                .any(|glyph| glyph.id == MISSING_GLYPH)
        };
        !known || layout.lines().flat_map(|line| line.runs()).any(has_missing)
    }
}

impl TextEngine for Text {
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

    fn line(&mut self, spec: &TextSpec, scale: f32) -> TextLine {
        let layout = self.layout_with_all_fonts(spec, None, scale);
        let Some(line) = layout.lines().next() else {
            return TextLine::default();
        };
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
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(text: &str) -> TextSpec {
        TextSpec {
            text: text.into(),
            family: BUILT_IN_FONT.into(),
            size: 16.0,
            weight: 400.0,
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
            let line = text.line(&spec("Hi, e\u{301}👩‍🚀!"), scale);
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
    fn text_read_from_the_right_is_listed_as_it_shows() {
        let line = Text::new().line(&spec("aאב"), 1.0);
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
        assert!(!text.knows_system_fonts);
        text.shape(&spec("日本"), None, 1.0);
        assert!(text.knows_system_fonts);
    }

    #[test]
    fn unknown_fonts_and_broken_files_do_no_harm() {
        let mut text = Text::new();
        assert!(text.add_font(b"not a font".to_vec()).is_empty());
        let unknown = TextSpec {
            family: "No Such Font".into(),
            ..spec("Still here")
        };
        assert!(!glyphs(&text.shape(&unknown, None, 1.0)).is_empty());
        assert_eq!(text.draw(999, 16.0, 1, 0.0), GlyphImage::default());
    }
}
