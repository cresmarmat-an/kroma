//! The list of things to draw, and the brush that fills it.

use std::rc::Rc;

use crate::color::{CLEAR, Color};
use crate::edit::Row;
use crate::fill::Fill;
use crate::geometry::{Area, Point, Size};
use crate::image::Image;
use crate::look::{Field, State};
use crate::path::{Path, Stroke};
use crate::shader::{Inputs, Shader};
use crate::style::{Border, Shadow, Visual};
use crate::text::{ShapedText, TextCache, TextEngine, TextSpec};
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
#[derive(Clone, Debug)]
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
    /// Text that is already broken into lines.
    Text {
        /// The letters.
        text: Rc<ShapedText>,
        /// The top left corner.
        origin: Point,
        /// The color or gradient. Colored letters such as emoji only use its opacity.
        fill: Fill,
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
#[derive(Clone, Debug)]
pub struct Primitive {
    /// What it is.
    pub drawing: Drawing,
    /// How it is turned and resized.
    pub transform: Transform,
    /// Where it may show.
    pub clip: Clip,
}

/// Stands for the part of a text that doesn't fit.
const CUT: &str = "…";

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
    pub(crate) clip: Clip,
    pub(crate) opacity: f32,
    pub(crate) transform: Transform,
    pub(crate) pixel: f32,
    /// Seconds since the app started.
    pub(crate) time: f32,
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

    /// Draws the shadow, background and border of a finished style.
    pub fn panel(&mut self, area: Area, visual: &Visual) {
        self.shadow(area, visual.radius, visual.shadow);
        self.shape(area, visual.radius, &visual.fill, visual.border, 0.0);
    }

    /// Writes one line in the middle of an area, in the control's own font and size.
    pub fn text(&mut self, area: Area, text: &str, fill: impl Into<Fill>) {
        self.text_at(area, text, fill, TextPlace::Center);
    }

    /// Writes text and says where it goes in the area.
    pub fn text_at(&mut self, area: Area, text: &str, fill: impl Into<Fill>, place: TextPlace) {
        let words = match place {
            TextPlace::Line => self.cut(text, area.width),
            TextPlace::Start | TextPlace::Center => text.into(),
        };
        let spec = TextSpec {
            text: words,
            ..self.font.clone()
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
        let fill = fill.into().fade(self.opacity);
        self.push(Drawing::Text {
            text: shaped,
            origin,
            fill,
        });
    }

    /// As much of a text as fits on a line, with a sign at the end if that isn't all.
    fn cut(&mut self, text: &str, width: f32) -> Rc<str> {
        let whole: Rc<str> = text.into();
        let spec = TextSpec {
            text: whole.clone(),
            ..self.font.clone()
        };
        let size = self.cache.shape(self.engine, &spec, None).size;
        // Areas are rounded to whole pixels, so text that just fits may look a bit too wide.
        if size.width <= width + self.pixel {
            return whole;
        }
        let room = width - self.text_size(CUT).width;
        let page = self.cache.page(self.engine, &spec, None);
        let shown = text.get(..page.fitting(room)).unwrap_or_default();
        format!("{}{CUT}", shown.trim_end()).into()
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
        self.clipped(room, 0.0, |paint| paint.rows(field, state, inside, room));
    }

    fn rows(&mut self, field: &Field, state: &State, inside: Area, room: Area) {
        let shown = field.shown;
        let spec = TextSpec {
            text: shown.text.clone(),
            ..self.font.clone()
        };
        let width = shown.many_lines.then_some(inside.width);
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
        let first = page
            .rows
            .partition_point(|row| top + row.top + row.height < room.y);
        for row in &page.rows[first..] {
            let y = self.whole(top + row.top);
            if y > room.bottom() {
                break;
            }
            self.row(field, state, row, Point::new(left, y));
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

    /// Writes one row of a text field, on top of what is selected in it.
    fn row(&mut self, field: &Field, state: &State, row: &Row, at: Point) {
        let shown = field.shown;
        if field.edited {
            let color = state.theme.accent.alpha(SELECTION_OPACITY);
            for (from, to) in row.stretches(&shown.selected) {
                let part = Area::new(at.x + from, at.y, to - from, row.height);
                self.rect(part, color);
            }
        }
        let words = shown.text.get(row.bytes.clone()).unwrap_or_default();
        if !words.is_empty() {
            self.words(at, words.into(), state.style.text);
        }
        for (from, to) in row.stretches(&shown.composing) {
            let line = Area::new(at.x + from, at.y + row.height, to - from, 1.0);
            self.rect(line, state.style.text);
        }
    }

    /// The closest whole physical pixel.
    fn whole(&self, length: f32) -> f32 {
        (length / self.pixel).round() * self.pixel
    }

    /// Writes one line that starts at a point.
    fn words(&mut self, origin: Point, text: Rc<str>, color: Color) {
        let spec = TextSpec {
            text,
            ..self.font.clone()
        };
        let shaped = self.cache.shape(self.engine, &spec, None);
        self.push(Drawing::Text {
            text: shaped,
            origin,
            fill: Fill::from(color).fade(self.opacity),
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
        self.push(Drawing::Shade {
            path: path.clone(),
            shader: shader.clone(),
            inputs: Rc::new(inputs),
            time: if shader.is_moving() { self.time } else { 0.0 },
            opacity: self.opacity,
        });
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
        });
    }
}

/// Width of the caret in a text field, in logical pixels.
pub(crate) const CARET_WIDTH: f32 = 1.5;
/// How much of the theme's accent lies over selected text.
const SELECTION_OPACITY: f32 = 0.3;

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
