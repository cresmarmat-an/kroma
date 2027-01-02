//! The list of things to draw, and the brush that fills it.

use std::ops::Range;
use std::rc::Rc;

use crate::color::{BLACK, CLEAR, Color};
use crate::edit::{Page, Row, Stretch};
use crate::fill::Fill;
use crate::geometry::{Area, Point, Size};
use crate::image::Image;
use crate::look::{Field, State};
use crate::path::{Path, Stroke};
use crate::rich::{Paint, Part, Rich};
use crate::shader::{Inputs, Shader};
use crate::style::{Blend, Border, Shadow, Style, Visual};
use crate::text::{CUT, Piece, ShapedText, TextCache, TextEngine, TextSpec};
use crate::transform::{STILL, Transform};

/// One rounded box, or the shadow of one.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    /// Where it is.
    pub area: Area,
    /// Background.
    pub fill: Fill,
    /// Line along the inside of the edge.
    pub border: Border,
    /// Corner rounding.
    pub radius: f32,
    /// How soft the edge is. 0 is sharp.
    pub blur: f32,
}

/// Something to draw, before it is turned or resized.
#[derive(Clone, Debug, PartialEq)]
pub enum Drawing {
    /// A rounded box or a shadow.
    Shape(Shape),
    /// A shape of any form.
    Path {
        /// The form.
        path: Path,
        /// The line along it. Without one, the inside is filled.
        stroke: Option<Stroke>,
        /// The color or gradient.
        fill: Fill,
    },
    /// The soft shadow of a shape of any form.
    Shadow {
        /// The form.
        path: Path,
        /// The color.
        color: Color,
        /// How soft the edge is. Never 0.
        blur: f32,
    },
    /// Text that is already broken into lines.
    Text {
        /// The letters.
        text: Rc<ShapedText>,
        /// The top left corner.
        origin: Point,
        /// The color or gradient. Colored letters such as emoji only use its opacity.
        fill: Fill,
        /// What the letters of each piece of the text use instead, if they have a color.
        colors: Rc<[Option<Color>]>,
    },
    /// A picture stretched over an area.
    Image {
        /// The picture.
        image: Image,
        /// Where it is.
        area: Area,
        /// Corner rounding.
        radius: f32,
        /// 0 is invisible and 1 is solid.
        opacity: f32,
    },
    /// The part of a picture that shows through a shape of any form.
    Cutout {
        /// The picture.
        image: Image,
        /// Where the whole picture would be.
        area: Area,
        /// The form.
        path: Path,
        /// 0 is invisible and 1 is solid.
        opacity: f32,
    },
    /**
        Nothing to see. What was drawn so far is kept, for programs after this that look at what is
        behind them.
    */
    Capture {
        /// The part they look at.
        area: Area,
        /// How far around it they look, in logical pixels.
        reach: f32,
    },
    /// A shape of any form that a program of the app fills.
    Shade {
        /// The form.
        path: Path,
        /// The program.
        shader: Shader,
        /// What it gets.
        inputs: Rc<Inputs>,
        /// Seconds since the app started. Always 0 for a program that doesn't use them.
        time: f32,
        /// 0 is invisible and 1 is solid.
        opacity: f32,
    },
}

impl Drawing {
    /// Whether it looks different a moment later, even if nothing happens.
    pub(crate) fn is_moving(&self) -> bool {
        matches!(self, Self::Shade { shader, .. } if shader.is_moving())
    }
}

/// An area that nothing is drawn outside of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clip {
    /// The area, before it is turned or resized.
    pub area: Area,
    /// Corner rounding.
    pub radius: f32,
    /// How the area is turned and resized.
    pub transform: Transform,
}

/// One thing to draw. Everything is in logical pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Primitive {
    /// What it is.
    pub drawing: Drawing,
    /// How it is turned and resized.
    pub transform: Transform,
    /// Where it may show.
    pub clip: Clip,
    /// How it mixes with what is behind it.
    pub blend: Blend,
}

/// Where text sits in an area that is larger than it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TextPlace {
    /// Top left, wrapping at the area's width.
    #[default]
    Start,
    /// In the middle, on one line.
    Center,
    /**
        On the left and in the middle of the height, on one line. What doesn't fit is cut off, and
        "…" shows that there is more.
    */
    Line,
}

/// Draws one control. Everything is in logical pixels, in window coordinates.
pub struct Painter<'a> {
    pub(crate) list: &'a mut Vec<Primitive>,
    pub(crate) cache: &'a mut TextCache,
    pub(crate) engine: &'a mut dyn TextEngine,
    pub(crate) font: TextSpec,
    /// What belongs to the label of the control alone.
    pub(crate) own: Option<Own>,
    /// Which words of another control this one lies on.
    pub(crate) part: Option<&'a Part>,
    pub(crate) clip: Clip,
    pub(crate) opacity: f32,
    pub(crate) blend: Blend,
    /// The control's own style, and how much it blurs what is behind it.
    pub(crate) glass: Option<(&'a Visual, f32)>,
    pub(crate) transform: Transform,
    pub(crate) pixel: f32,
    /// Seconds since the app started.
    pub(crate) time: f32,
}

/// What a label has that other words in the same control don't.
#[derive(Clone)]
pub(crate) struct Own {
    pub label: Rc<str>,
    pub rich: Option<Rc<Rich>>,
    /// The selected part, and the color that lies behind it.
    pub selected: Range<usize>,
    pub selection: Color,
}

impl Painter<'_> {
    /// Fills an area with one color.
    pub fn rect(&mut self, area: Area, color: Color) {
        self.rounded(area, 0.0, color);
    }

    /// Fills an area with round corners.
    pub fn rounded(&mut self, area: Area, radius: f32, fill: impl Into<Fill>) {
        self.shape(area, radius, &fill.into(), Border::default(), 0.0);
    }

    /// Draws a line along the inside of an area's edge.
    pub fn outline(&mut self, area: Area, radius: f32, width: f32, color: Color) {
        self.shape(area, radius, &CLEAR.into(), Border { width, color }, 0.0);
    }

    /// Draws a circle.
    pub fn circle(&mut self, center: impl Into<Point>, radius: f32, fill: impl Into<Fill>) {
        let center = center.into();
        let size = radius * 2.0;
        self.rounded(
            Area::new(center.x - radius, center.y - radius, size, size),
            radius,
            fill,
        );
    }

    /// Fills a shape of any form.
    pub fn fill(&mut self, path: &Path, fill: impl Into<Fill>) {
        let fill = fill.into().fade(self.opacity);
        self.draw_path(path, None, fill);
    }

    /// Draws a line along a path. A plain number is a line of that width.
    pub fn stroke(&mut self, path: &Path, stroke: impl Into<Stroke>, fill: impl Into<Fill>) {
        let fill = fill.into().fade(self.opacity);
        self.draw_path(path, Some(stroke.into()), fill);
    }

    /// Draws a straight line with round ends.
    pub fn line(
        &mut self,
        from: impl Into<Point>,
        to: impl Into<Point>,
        width: f32,
        fill: impl Into<Fill>,
    ) {
        let (from, to, fill) = (from.into(), to.into(), fill.into());
        if fill.solid().is_none() {
            // Turning the line would turn its gradient too.
            self.stroke(&Path::new().move_to(from).line_to(to), width, fill);
            return;
        }
        // A turned box is exact at any size, and nothing has to be prepared for it.
        let (across, down) = (to.x - from.x, to.y - from.y);
        let along = Transform {
            offset: from,
            ..Transform::turn(down.atan2(across).to_degrees())
        };
        let area = Area::new(0.0, 0.0, across.hypot(down), 0.0).grow(width / 2.0);
        self.within(along, |paint| paint.rounded(area, width / 2.0, fill));
    }

    /// Draws the soft shadow of an area.
    pub fn shadow(&mut self, area: Area, radius: f32, shadow: Shadow) {
        if shadow.color.opacity > 0.0 {
            let fill = Fill::from(shadow.color);
            self.shape(
                area.down(shadow.drop),
                radius,
                &fill,
                Border::default(),
                shadow.blur,
            );
        }
    }

    /**
        Draws the soft shadow of a shape of any form. Draw it before the shape itself. In a
        see-through window, this is the shadow that the window's shape has on what is behind it.
    */
    pub fn shadow_of(&mut self, path: &Path, shadow: Shadow) {
        if shadow.color.opacity <= 0.0 {
            return;
        }
        let path = path.clone().moved(0.0, shadow.drop);
        if shadow.blur > 0.0 {
            let opacity = shadow.color.opacity * self.opacity;
            self.push(Drawing::Shadow {
                path,
                color: shadow.color.alpha(opacity),
                blur: shadow.blur,
            });
        } else {
            self.fill(&path, shadow.color);
        }
    }

    /**
        Draws the shadow, background and border of a finished style. For the control's own one, it
        also blurs what is behind it, if [`Style::backdrop_blur`](crate::style::Style::backdrop_blur)
        asks for that.
    */
    pub fn panel(&mut self, area: Area, visual: &Visual) {
        let glass = self
            .glass
            .filter(|(own, blur)| std::ptr::eq(*own, visual) && *blur > 0.0);
        if let Some((_, blur)) = glass {
            // Glass doesn't show its own shadow, so what is behind is kept before that is drawn.
            self.capture(area, blur * BLUR_REACH);
            self.shadow(area, visual.radius, visual.shadow);
            self.frost(area, visual.radius, blur);
            self.shape(area, visual.radius, &visual.fill, visual.border, 0.0);
            return;
        }
        self.shadow(area, visual.radius, visual.shadow);
        self.shape(area, visual.radius, &visual.fill, visual.border, 0.0);
    }

    /// Writes one line in the middle of an area, in the control's own font and size.
    pub fn text(&mut self, area: Area, text: &str, fill: impl Into<Fill>) {
        self.text_at(area, text, fill, TextPlace::Center);
    }

    /// Writes text and says where it goes in the area.
    pub fn text_at(&mut self, area: Area, text: &str, fill: impl Into<Fill>, place: TextPlace) {
        if let Some(own) = self.own.clone().filter(|own| *own.label == *text) {
            self.label_at(area, &own, &fill.into(), place);
            return;
        }
        let spec = TextSpec {
            text: text.into(),
            ..self.font.clone()
        };
        self.write(area, spec, fill.into(), Rc::default(), place);
    }

    /**
        Writes text in which every part has a color of its own, such as colored code. All of it is
        set as one text, so letters that join or lean on each other do so across two colors too.
    */
    pub fn text_in_colors(&mut self, area: Area, parts: &[(&str, Color)], place: TextPlace) {
        let parts = parts
            .iter()
            .map(|&(words, color)| (words, Piece::default(), Some(color)));
        // Every letter is in a part, so this color never shows.
        self.write_parts(area, parts, BLACK.into(), place);
    }

    /**
        The same as [`text_in_colors`](Self::text_in_colors), for parts that can also be bold, lean
        to the right, or have another font or size:

        ```
        # use kroma_core::color::Color;
        # use kroma_core::geometry::Area;
        # use kroma_core::paint::{Painter, TextPlace};
        # use kroma_core::style::Style;
        # fn draw(painter: &mut Painter, line: Area, black: Color, gray: Color) {
        let code = Style::new();
        let comment = Style::new().text(gray).italic(true);
        let parts = [("let a = 1; ", &code), ("// the first", &comment)];
        painter.text_in_styles(line, &parts, black, TextPlace::Line);
        # }
        ```

        A style without a color takes `fill`, and whatever else it leaves out is as in the rest of
        the control. What isn't about letters, such as a border, does nothing here.
    */
    pub fn text_in_styles(
        &mut self,
        area: Area,
        parts: &[(&str, &Style)],
        fill: impl Into<Fill>,
        place: TextPlace,
    ) {
        let parts = parts.iter().map(|&(words, style)| {
            let piece = Piece {
                family: style.font.clone(),
                size: style.font_size,
                weight: style.font_weight,
                italic: style.italic,
                joined: style.ligatures,
                ..Piece::default()
            };
            (words, piece, style.text)
        });
        self.write_parts(area, parts, fill.into(), place);
    }

    fn write_parts<'t>(
        &mut self,
        area: Area,
        parts: impl Iterator<Item = (&'t str, Piece, Option<Color>)>,
        fill: Fill,
        place: TextPlace,
    ) {
        let (mut text, mut pieces, mut colors) = (String::new(), Vec::new(), Vec::new());
        for (words, piece, color) in parts {
            let start = text.len();
            text.push_str(words);
            pieces.push(Piece {
                bytes: start..text.len(),
                ..piece
            });
            colors.push(color.map(|color| color.alpha(color.opacity * self.opacity)));
        }
        let spec = TextSpec {
            pieces: pieces.into(),
            text: text.into(),
            ..self.font.clone()
        };
        self.write(area, spec, fill, colors.into(), place);
    }

    /// Writes text that isn't the control's own label.
    fn write(
        &mut self,
        area: Area,
        spec: TextSpec,
        fill: Fill,
        colors: Rc<[Option<Color>]>,
        place: TextPlace,
    ) {
        let spec = match place {
            TextPlace::Line => self.cut_spec(spec, area.width),
            TextPlace::Start | TextPlace::Center => spec,
        };
        let max_width = match place {
            TextPlace::Start => Some(area.width),
            TextPlace::Center | TextPlace::Line => None,
        };
        let shaped = self.cache.shape(self.engine, &spec, max_width);
        let origin = match place {
            TextPlace::Start => Point::new(area.x, area.y),
            TextPlace::Line => Point::new(area.x, area.center().y - shaped.size.height / 2.0),
            TextPlace::Center => {
                let center = area.center();
                Point::new(
                    center.x - shaped.size.width / 2.0,
                    center.y - shaped.size.height / 2.0,
                )
            }
        };
        let fill = fill.fade(self.opacity);
        self.push(Drawing::Text {
            text: shaped,
            origin,
            fill,
            colors,
        });
    }

    /// Writes the control's own label, with the styles of its parts and what is selected in it.
    fn label_at(&mut self, area: Area, own: &Own, fill: &Fill, place: TextPlace) {
        let (pieces, paints) = match &own.rich {
            Some(rich) => (rich.pieces.clone(), rich.paints.as_slice()),
            None => (Rc::default(), &[][..]),
        };
        let whole = TextSpec {
            text: own.label.clone(),
            pieces,
            ..self.font.clone()
        };
        let spec = match place {
            TextPlace::Line => self.cut_spec(whole, area.width),
            TextPlace::Start | TextPlace::Center => whole,
        };
        let max_width = match place {
            TextPlace::Start => Some(area.width),
            TextPlace::Center | TextPlace::Line => None,
        };
        let width = Some(max_width.unwrap_or(f32::MAX));
        let page = self.cache.page(self.engine, &spec, width);
        let origin = match place {
            TextPlace::Start => Point::new(area.x, area.y),
            TextPlace::Line => Point::new(area.x, area.center().y - page.height() / 2.0),
            TextPlace::Center => Point::new(
                area.center().x - page.width() / 2.0,
                area.center().y - page.height() / 2.0,
            ),
        };
        let parts = || spec.pieces.iter().map(|piece| &piece.bytes).zip(paints);
        for (bytes, color) in parts().filter_map(|(bytes, paint)| Some((bytes, paint.fill?))) {
            self.behind(&page, origin, bytes, MARK_RADIUS, color);
        }
        self.behind(&page, origin, &own.selected, 0.0, own.selection);
        self.letters(&page, &spec, max_width, origin, fill, paints);
        for (bytes, paint) in parts() {
            let color = paint.color.map_or_else(|| fill.clone(), Fill::from);
            for stretch in page.stretches(bytes) {
                let size = self.font.size;
                if paint.underlined {
                    self.text_line(origin, &stretch, size * UNDER, &color);
                }
                if paint.crossed_out {
                    self.text_line(origin, &stretch, -size * THROUGH, &color);
                }
            }
        }
    }

    /// Writes the letters of a page, each paragraph where its first row is.
    fn letters(
        &mut self,
        page: &Page,
        spec: &TextSpec,
        max_width: Option<f32>,
        origin: Point,
        fill: &Fill,
        paints: &[Paint],
    ) {
        let faded = |color: Color| color.alpha(color.opacity * self.opacity);
        let colors: Rc<[_]> = paints.iter().map(|paint| paint.color.map(faded)).collect();
        let fill = fill.fade(self.opacity);
        if spec.pieces.is_empty() {
            let text = self.cache.shape(self.engine, spec, max_width);
            self.push(Drawing::Text {
                text,
                origin,
                fill,
                colors,
            });
            return;
        }
        // Sizes can differ from line to line, so the page decides where each paragraph is.
        for rows in page.rows.chunk_by(|one, next| one.number == next.number) {
            let part = spec.part(rows[0].paragraph());
            if part.text.is_empty() {
                continue;
            }
            let text = self.cache.shape(self.engine, &part, max_width);
            self.push(Drawing::Text {
                text,
                origin: Point::new(origin.x, origin.y + self.whole(rows[0].top)),
                fill: fill.clone(),
                colors: colors.clone(),
            });
        }
    }

    /// Draws a line under the words of another control that this one lies on.
    pub(crate) fn part_line(&mut self, at: Point, color: Color) {
        let stretches = self.part.map(|part| part.stretches.clone());
        for stretch in stretches.iter().flat_map(|stretches| stretches.iter()) {
            self.text_line(at, stretch, self.font.size * UNDER, &color.into());
        }
    }

    /// Draws a ring around the words of another control that this one lies on.
    pub(crate) fn part_ring(&mut self, at: Point, color: Color) {
        let stretches = self.part.map(|part| part.stretches.clone());
        for stretch in stretches.iter().flat_map(|stretches| stretches.iter()) {
            let area = stretch.area.across(at.x).down(at.y);
            let around = Area {
                x: area.x - PART_RING_GAP,
                width: area.width + PART_RING_GAP * 2.0,
                ..area
            };
            self.outline(around, MARK_RADIUS, PART_RING_WIDTH, color);
        }
    }

    /// Fills what lies behind a part of a text.
    fn behind(&mut self, page: &Page, at: Point, part: &Range<usize>, radius: f32, color: Color) {
        for Stretch { area, .. } in page.stretches(part) {
            let place = Area::new(at.x + area.x, at.y + area.y, area.width, area.height);
            self.rounded(self.whole_rows(place), radius, color);
        }
    }

    /// Draws a line along some letters, so far below the line that they stand on.
    fn text_line(&mut self, at: Point, stretch: &Stretch, below: f32, fill: &Fill) {
        let height = self.whole(self.font.size * LINE_THICKNESS).max(self.pixel);
        let line = Area {
            x: at.x + stretch.area.x,
            y: self.whole(at.y + stretch.baseline + below),
            width: stretch.area.width,
            height,
        };
        self.rounded(line, 0.0, fill);
    }

    /// As much of a text as fits on a line, with a sign at the end if that isn't all.
    fn cut_spec(&mut self, whole: TextSpec, width: f32) -> TextSpec {
        // Areas are rounded to whole pixels, so text that just fits may look a bit too wide.
        let fitting = self.cache.fitting(self.engine, &whole, width, self.pixel);
        let Some(shown) = fitting else {
            return whole;
        };
        let part = whole.part(0..shown);
        let text: Rc<str> = format!("{}{CUT}", part.text).into();
        // The sign looks like the letters before it.
        let pieces = part.pieces.iter().map(|piece| {
            let is_last = !piece.bytes.is_empty() && piece.bytes.end == part.text.len();
            let end = if is_last { text.len() } else { piece.bytes.end };
            Piece {
                bytes: piece.bytes.start..end,
                ..piece.clone()
            }
        });
        TextSpec {
            pieces: pieces.collect(),
            text: text.clone(),
            ..part.clone()
        }
    }

    /**
        Writes the text of a text field, with its hint, its selection and its caret. It goes
        between the paddings of the control's style, because that is where clicks look for it.
    */
    pub fn field(&mut self, state: &State) {
        let Some(field) = &state.field else {
            return;
        };
        let inside = state.content();
        let room = Area {
            width: inside.width + CARET_WIDTH,
            ..if field.shown.many_lines {
                // Lines that are scrolled away go up to the border.
                let edge = state.style.border.width;
                Area {
                    y: state.area.y + edge,
                    height: state.area.height - edge * 2.0,
                    ..inside
                }
            } else {
                // Letters may be higher than the padding leaves room for.
                Area {
                    y: state.area.y,
                    height: state.area.height,
                    ..inside
                }
            }
        };
        if field.shown.numbers {
            self.numbers(field, state, inside, room);
        }
        self.clipped(room, 0.0, |paint| paint.rows(field, state, inside, room));
    }

    fn rows(&mut self, field: &Field, state: &State, inside: Area, room: Area) {
        let shown = field.shown;
        let spec = TextSpec {
            text: shown.text.clone(),
            ..self.font.clone()
        };
        let width = shown.longest_row(inside.width);
        let page = self.cache.page(self.engine, &spec, width);
        let left = inside.x - field.moved.x;
        let top = if shown.many_lines {
            inside.y - field.moved.y
        } else {
            inside.center().y - page.height() / 2.0
        };
        if shown.text.is_empty() {
            let place = Area {
                x: left,
                y: self.whole(top),
                width: if shown.many_lines {
                    inside.width
                } else {
                    f32::MAX
                },
                height: 0.0,
            };
            let color = state.theme.text_quiet;
            self.text_at(place, &shown.hint, color, TextPlace::Start);
        }
        // A long line has several rows, but its colors are only asked for once.
        let mut colors = (usize::MAX, Vec::new());
        for row in page.rows_between(room.y - top, room.bottom() - top) {
            let place = self.whole_rows(Area::new(left, top + row.top, inside.width, row.height));
            if let Some(highlighter) = field.highlighter.filter(|_| colors.0 != row.number) {
                let line = shown.text.get(row.paragraph()).unwrap_or_default();
                colors = (row.number, highlighter.colors(row.number, line));
            }
            self.row(field, state, row, place, &colors.1);
        }
        if field.caret_shows {
            let caret = page.caret_area(shown.caret);
            let place = Area {
                x: self.whole(left + caret.x),
                y: self.whole(top + caret.y),
                width: self.whole(CARET_WIDTH).max(self.pixel),
                height: caret.height,
            };
            self.rect(place, state.style.text);
        }
    }

    /// Writes the numbers of the lines that show, to the left of them.
    fn numbers(&mut self, field: &Field, state: &State, inside: Area, room: Area) {
        let shown = field.shown;
        let spec = TextSpec {
            text: shown.text.clone(),
            ..self.font.clone()
        };
        let width = shown.longest_row(inside.width);
        let page = self.cache.page(self.engine, &spec, width);
        let top = inside.y - field.moved.y;
        let right = inside.x - self.font.size * NUMBER_GAP;
        let typed_in = field.edited.then(|| page.row(shown.caret).number);
        let beside = Area::new(state.area.x, room.y, inside.x - state.area.x, room.height);
        self.clipped(beside, 0.0, |paint| {
            let rows = page.rows_between(room.y - top, room.bottom() - top);
            for row in rows.iter().filter(|row| row.starts_line()) {
                let number = (row.number + 1).to_string();
                let length = paint.text_size(&number).width;
                let place = Area {
                    x: paint.whole(right - length),
                    y: paint.whole(top + row.top),
                    width: length,
                    height: row.height,
                };
                let color = if typed_in == Some(row.number) {
                    state.style.text
                } else {
                    state.theme.text_quiet
                };
                paint.text_at(place, &number, color, TextPlace::Start);
            }
        });
    }

    /// Writes one row of a text field at its place, on top of what is selected in it.
    fn row(
        &mut self,
        field: &Field,
        state: &State,
        row: &Row,
        place: Area,
        colors: &[(Range<usize>, Color)],
    ) {
        let shown = field.shown;
        if field.edited {
            let color = state.theme.accent.alpha(SELECTION_OPACITY);
            for (from, to) in row.stretches(&shown.selected) {
                let part = Area::new(place.x + from, place.y, to - from, place.height);
                self.rect(part, color);
            }
        }
        let start = row.paragraph().start;
        let whole = TextSpec {
            text: shown.text.clone(),
            pieces: colors
                .iter()
                .map(|(bytes, _)| Piece {
                    bytes: start + bytes.start..start + bytes.end,
                    ..Piece::default()
                })
                .collect(),
            ..self.font.clone()
        };
        let words = whole.part(row.bytes.clone());
        if !words.text.is_empty() {
            let colors = colors.iter().map(|(_, color)| *color);
            let at = Point::new(place.x, place.y);
            self.words(at, &words, state.style.text, colors);
        }
        for (from, to) in row.stretches(&shown.composing) {
            let line = Area::new(place.x + from, place.y + row.height, to - from, 1.0);
            self.rect(line, state.style.text);
        }
    }

    /// The same area from a whole pixel to a whole pixel, so that no line shows between it and the
    /// one in the next row.
    fn whole_rows(&self, area: Area) -> Area {
        let top = self.whole(area.y);
        Area {
            y: top,
            height: self.whole(area.bottom()) - top,
            ..area
        }
    }

    /// The closest whole physical pixel.
    fn whole(&self, length: f32) -> f32 {
        (length / self.pixel).round() * self.pixel
    }

    /// Writes one line that starts at a point. Its pieces have colors of their own.
    fn words(
        &mut self,
        origin: Point,
        spec: &TextSpec,
        color: Color,
        colors: impl Iterator<Item = Color>,
    ) {
        let shaped = self.cache.shape(self.engine, spec, None);
        let faded = |color: Color| color.alpha(color.opacity * self.opacity);
        self.push(Drawing::Text {
            text: shaped,
            origin,
            fill: Fill::from(color).fade(self.opacity),
            colors: colors.map(|color| Some(faded(color))).collect(),
        });
    }

    /// Writes everything `draw` writes in another size and weight. 400 is normal and 700 is bold.
    pub fn lettered(&mut self, size: f32, weight: f32, draw: impl FnOnce(&mut Self)) {
        let other = TextSpec {
            size,
            weight,
            ..self.font.clone()
        };
        self.write_in(other, draw);
    }

    /// Writes everything `draw` writes in another font family.
    pub fn font(&mut self, family: impl Into<Rc<str>>, draw: impl FnOnce(&mut Self)) {
        let other = TextSpec {
            family: family.into(),
            ..self.font.clone()
        };
        self.write_in(other, draw);
    }

    /// Writes everything `draw` writes with letters that lean to the right.
    pub fn italic(&mut self, draw: impl FnOnce(&mut Self)) {
        let other = TextSpec {
            italic: true,
            ..self.font.clone()
        };
        self.write_in(other, draw);
    }

    /// Writes everything `draw` writes without joining signs such as `=>` into one.
    pub fn without_ligatures(&mut self, draw: impl FnOnce(&mut Self)) {
        let other = TextSpec {
            joined: false,
            ..self.font.clone()
        };
        self.write_in(other, draw);
    }

    fn write_in(&mut self, font: TextSpec, draw: impl FnOnce(&mut Self)) {
        let outside = std::mem::replace(&mut self.font, font);
        draw(self);
        self.font = outside;
    }

    /// How large text would be on one line, in the control's own font and size.
    pub fn text_size(&mut self, text: &str) -> Size {
        let spec = TextSpec {
            text: text.into(),
            ..self.font.clone()
        };
        self.cache.shape(self.engine, &spec, None).size
    }

    /// Stretches a picture over an area.
    pub fn image(&mut self, area: Area, image: &Image, radius: f32) {
        self.push(Drawing::Image {
            image: image.clone(),
            area,
            radius,
            opacity: self.opacity,
        });
    }

    /// Fills a shape of any form with a picture. What doesn't fit is cut off, not squeezed.
    pub fn picture(&mut self, path: &Path, image: &Image) {
        self.picture_over(path, image, image.cover(path.bounds()));
    }

    /**
        Fills a shape of any form with the part of a picture that lies behind it, when the whole
        picture is stretched over `area`. That lets a look choose which part shows.
    */
    pub fn picture_over(&mut self, path: &Path, image: &Image, area: Area) {
        self.push(Drawing::Cutout {
            area,
            image: image.clone(),
            path: path.clone(),
            opacity: self.opacity,
        });
    }

    /**
        Fills a shape of any form with a program of your own that runs on the GPU. It is made
        ready when it is first drawn, so apps without one don't pay for it.

        ```
        use kroma_core::geometry::Area;
        use kroma_core::look::State;
        use kroma_core::paint::Painter;
        use kroma_core::path::Path;
        use kroma_core::shader::{Inputs, Shader};

        fn sky(paint: &mut Painter, state: &State) {
            let shader = Shader::new(
                "fn shade(spot: Spot) -> vec4f {
                    return vec4f(0.2, 0.4 + values.sun * spot.place.y, 0.9, 1.0);
                }",
            );
            let window = Path::rounded(state.area, [20.0; 4]);
            paint.shade(&window, &shader, Inputs::new().set("sun", state.hover_amount * 0.5));
        }
        ```
    */
    pub fn shade(&mut self, path: &Path, shader: &Shader, inputs: Inputs) {
        if shader.looks_behind() {
            // It may look anywhere, so all of the window is kept.
            self.capture(path.bounds(), f32::INFINITY);
        }
        self.push_shade(path, shader, inputs);
    }

    fn push_shade(&mut self, path: &Path, shader: &Shader, inputs: Inputs) {
        self.push(Drawing::Shade {
            path: path.clone(),
            shader: shader.clone(),
            inputs: Rc::new(inputs),
            time: if shader.is_moving() { self.time } else { 0.0 },
            opacity: self.opacity,
        });
    }

    /**
        Fills an area with round corners with what is behind it, blurred like frosted glass. `blur`
        is how wide a sharp edge gets, in logical pixels. Draw a see-through color over it to tint
        the glass. For glass of any form, or glass that bends the light, use [`Painter::shade`].
    */
    pub fn backdrop_blur(&mut self, area: Area, radius: f32, blur: f32) {
        self.capture(area, blur * BLUR_REACH);
        self.frost(area, radius, blur);
    }

    fn frost(&mut self, area: Area, radius: f32, blur: f32) {
        thread_local! {
            static FROST: Shader = Shader::new(FROST_CODE);
        }
        let path = Path::rounded(area, [radius; 4]);
        let shader = FROST.with(Clone::clone);
        self.push_shade(&path, &shader, Inputs::new().set("blur", blur));
    }

    fn capture(&mut self, area: Area, reach: f32) {
        self.push(Drawing::Capture { area, reach });
    }

    /// Turns everything `draw` draws clockwise around a point.
    pub fn turned(&mut self, degrees: f32, center: impl Into<Point>, draw: impl FnOnce(&mut Self)) {
        self.within(Transform::around(center.into(), 1.0, degrees), draw);
    }

    /// Moves everything `draw` draws, so a drawing can count from a corner of its own.
    pub fn moved(&mut self, right: f32, down: f32, draw: impl FnOnce(&mut Self)) {
        let shift = Transform {
            offset: Point::new(right, down),
            ..STILL
        };
        self.within(shift, draw);
    }

    /// Draws everything `draw` draws larger or smaller, seen from a point.
    pub fn scaled(&mut self, factor: f32, center: impl Into<Point>, draw: impl FnOnce(&mut Self)) {
        self.within(Transform::around(center.into(), factor, 0.0), draw);
    }

    /// Fades everything `draw` draws. 0 is invisible and 1 is solid.
    pub fn faded(&mut self, opacity: f32, draw: impl FnOnce(&mut Self)) {
        let outside = self.opacity;
        self.opacity *= opacity;
        draw(self);
        self.opacity = outside;
    }

    /// Mixes everything `draw` draws with what is behind it in another way than lying on top.
    pub fn blended(&mut self, blend: Blend, draw: impl FnOnce(&mut Self)) {
        let outside = std::mem::replace(&mut self.blend, blend);
        draw(self);
        self.blend = outside;
    }

    /**
        Cuts off everything `draw` draws outside an area with round corners. Inside another cut,
        both count, unless one of the two is turned. Then only the inner one does.
    */
    pub fn clipped(&mut self, area: Area, radius: f32, draw: impl FnOnce(&mut Self)) {
        let outside = self.clip;
        self.clip = Clip {
            area,
            radius,
            transform: self.transform,
        }
        .inside(&outside);
        draw(self);
        self.clip = outside;
    }

    /// The size of one physical pixel, for lines that should be as thin as the screen allows.
    pub fn pixel(&self) -> f32 {
        self.pixel
    }

    fn within(&mut self, transform: Transform, draw: impl FnOnce(&mut Self)) {
        let outside = self.transform;
        self.transform = transform.then(&outside);
        draw(self);
        self.transform = outside;
    }

    fn draw_path(&mut self, path: &Path, stroke: Option<Stroke>, fill: Fill) {
        self.push(Drawing::Path {
            path: path.clone(),
            stroke,
            fill,
        });
    }

    fn shape(&mut self, area: Area, radius: f32, fill: &Fill, border: Border, blur: f32) {
        let border = Border {
            color: border.color.alpha(border.color.opacity * self.opacity),
            ..border
        };
        self.push(Drawing::Shape(Shape {
            area,
            fill: fill.fade(self.opacity),
            border,
            radius,
            blur,
        }));
    }

    fn push(&mut self, drawing: Drawing) {
        self.list.push(Primitive {
            drawing,
            transform: self.transform,
            clip: self.clip,
            blend: self.blend,
        });
    }
}

/// What fills an area with what is behind it.
const FROST_CODE: &str = "fn shade(spot: Spot) -> vec4f {
    return backdrop_soft(spot.place, values.blur);
}";
/// How far around itself a blurred spot is mixed from, for a blur of 1.
const BLUR_REACH: f32 = 2.0;

/// Width of the caret in a text field, in logical pixels.
pub(crate) const CARET_WIDTH: f32 = 1.5;
/// Space between the number of a line and the line, for letters one pixel high.
pub(crate) const NUMBER_GAP: f32 = 1.25;
/// How much of the theme's accent lies over selected text.
pub(crate) const SELECTION_OPACITY: f32 = 0.3;
/// The ring around a link among other words stays between the letters and their neighbors.
const PART_RING_GAP: f32 = 3.0;
const PART_RING_WIDTH: f32 = 1.5;
/// How round the corners are of what lies behind a part of a text, in logical pixels.
const MARK_RADIUS: f32 = 3.0;
/**
    The lines under and through letters: how thick they are, and how far from the line that the
    letters stand on. All of it is for a font size of 1.
*/
const LINE_THICKNESS: f32 = 0.065;
const UNDER: f32 = 0.12;
const THROUGH: f32 = 0.3;

impl Clip {
    /// Both clips at once, as far as one area can express that.
    pub(crate) fn inside(self, outside: &Self) -> Self {
        if self.transform.is_turned() || outside.transform.is_turned() {
            return self;
        }
        let onto_self = |point: Point| self.transform.undo(outside.transform.apply(point));
        let (area, low) = (
            outside.area,
            onto_self(Point::new(outside.area.x, outside.area.y)),
        );
        let high = onto_self(Point::new(area.right(), area.bottom()));
        let outside_area = Area::around(&[low, high]);
        let area = self.area.intersect(outside_area);
        let radius = if is_nearly(area, self.area) {
            self.radius
        } else if is_nearly(area, outside_area) {
            outside.radius * outside.transform.scale / self.transform.scale
        } else {
            // Some corners are new, and rounding those would cut off too much.
            0.0
        };
        Self {
            area,
            radius,
            ..self
        }
    }
}

/// Whether two areas only differ by what rounding numbers leaves behind.
fn is_nearly(one: Area, other: Area) -> bool {
    const SLACK: f32 = 0.01;
    [
        one.x - other.x,
        one.y - other.y,
        one.right() - other.right(),
        one.bottom() - other.bottom(),
    ]
    .iter()
    .all(|apart| apart.abs() < SLACK)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(area: Area, transform: Transform) -> Clip {
        Clip {
            area,
            radius: 0.0,
            transform,
        }
    }

    #[test]
    fn a_clip_in_a_clip_shows_what_both_show() {
        let outside = clip(Area::new(0.0, 0.0, 10.0, 10.0), STILL);
        let twice = Transform::around(Point::default(), 2.0, 0.0);
        let inside = clip(Area::new(2.0, 2.0, 10.0, 10.0), twice).inside(&outside);
        assert_eq!(inside.area, Area::new(2.0, 2.0, 3.0, 3.0));
    }

    #[test]
    fn a_round_clip_stays_round_anywhere_in_a_larger_one() {
        let outside = clip(Area::new(0.0, 0.0, 1440.0, 900.0), STILL);
        for step in 0..1000 {
            let place = step as f32 * 1.337 + 0.1;
            let round = Clip {
                radius: 17.0,
                ..clip(Area::new(place, place * 0.6, 34.3, 34.3), STILL)
            };
            assert_eq!(round.inside(&outside).radius, 17.0, "at {place}");
        }
    }

    #[test]
    fn a_turned_clip_counts_alone() {
        let outside = clip(Area::new(0.0, 0.0, 10.0, 10.0), STILL);
        let turned = clip(
            Area::new(2.0, 2.0, 100.0, 100.0),
            Transform::around(Point::default(), 1.0, 45.0),
        );
        assert_eq!(turned.inside(&outside), turned);
    }
}
