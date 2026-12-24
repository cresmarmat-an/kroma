//! The list of things to draw, and the brush that fills it.

use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::color::{CLEAR, Color};
use crate::geometry::{Area, Point, Size};
use crate::style::{Border, Fill, Shadow, Visual};
use crate::text::{ShapedText, TextCache, TextEngine, TextSpec};

/// A picture. Copies share the same pixels.
#[derive(Clone, Debug)]
pub struct Image {
    id: u64,
    width: u32,
    height: u32,
    pixels: Arc<[u8]>,
}

/// Why pixels could not become an [`Image`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WrongPixelCount {
    /// Bytes the size calls for.
    pub expected: usize,
    /// Bytes that were given.
    pub given: usize,
}

impl std::fmt::Display for WrongPixelCount {
    fn fmt(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(
            formatter,
            "the image size needs {} bytes, not {}",
            self.expected, self.given
        )
    }
}

impl std::error::Error for WrongPixelCount {}

impl Image {
    /// Makes a picture from rows of red, green, blue and opacity bytes.
    pub fn from_rgba(width: u32, height: u32, pixels: Vec<u8>) -> Result<Self, WrongPixelCount> {
        static NEXT_ID: AtomicU64 = AtomicU64::new(1);
        let expected = (width as usize)
            .saturating_mul(height as usize)
            .saturating_mul(4);
        if pixels.len() != expected {
            return Err(WrongPixelCount {
                expected,
                given: pixels.len(),
            });
        }
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        Ok(Self {
            id,
            width,
            height,
            pixels: pixels.into(),
        })
    }

    /// A number no other picture in this program has.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Rows of red, green, blue and opacity bytes.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }
}

/// One rounded box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// Where it is.
    pub area: Area,
    /// Nothing outside this is drawn.
    pub clip: Area,
    /// Background.
    pub fill: Fill,
    /// Line along the inside of the edge.
    pub border: Border,
    /// Corner rounding.
    pub radius: f32,
    /// How soft the edge is. 0 is sharp.
    pub blur: f32,
}

/// One thing to draw. Areas are in logical pixels.
#[derive(Clone, Debug)]
pub enum Primitive {
    /// A rounded box or a shadow.
    Shape(Shape),
    /// Text that is already broken into lines.
    Text {
        /// The letters.
        text: Rc<ShapedText>,
        /// The top left corner.
        origin: Point,
        /// Size on screen compared to the size it was shaped for.
        zoom: f32,
        /// Text color. Colored letters such as emoji only use its opacity.
        color: Color,
        /// Nothing outside this is drawn.
        clip: Area,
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
        /// Nothing outside this is drawn.
        clip: Area,
    },
}

/// Where text sits in an area that is larger than it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TextPlace {
    /// Top left, wrapping at the area's width.
    #[default]
    Start,
    /// In the middle, on one line.
    Center,
}

/// Draws one control. Everything is in logical pixels, in window coordinates.
pub struct Painter<'a> {
    pub(crate) list: &'a mut Vec<Primitive>,
    pub(crate) cache: &'a mut TextCache,
    pub(crate) engine: &'a mut dyn TextEngine,
    pub(crate) font: TextSpec,
    pub(crate) clip: Area,
    pub(crate) opacity: f32,
    pub(crate) zoom: f32,
    pub(crate) pivot: Point,
    pub(crate) pixel: f32,
}

impl Painter<'_> {
    /// Fills an area with one color.
    pub fn rect(&mut self, area: Area, color: Color) {
        self.rounded(area, 0.0, color);
    }

    /// Fills an area with round corners.
    pub fn rounded(&mut self, area: Area, radius: f32, fill: impl Into<Fill>) {
        self.shape(area, radius, fill.into(), Border::default(), 0.0);
    }

    /// Draws a line along the inside of an area's edge.
    pub fn outline(&mut self, area: Area, radius: f32, width: f32, color: Color) {
        self.shape(area, radius, CLEAR.into(), Border { width, color }, 0.0);
    }

    /// Draws a circle.
    pub fn circle(&mut self, center: Point, radius: f32, fill: impl Into<Fill>) {
        let size = radius * 2.0;
        self.rounded(
            Area::new(center.x - radius, center.y - radius, size, size),
            radius,
            fill,
        );
    }

    /// Draws the soft shadow of an area.
    pub fn shadow(&mut self, area: Area, radius: f32, shadow: Shadow) {
        if shadow.color.opacity > 0.0 {
            let fill = shadow.color.into();
            self.shape(
                area.down(shadow.drop),
                radius,
                fill,
                Border::default(),
                shadow.blur,
            );
        }
    }

    /// Draws the shadow, background and border of a finished style.
    pub fn panel(&mut self, area: Area, visual: &Visual) {
        self.shadow(area, visual.radius, visual.shadow);
        self.shape(area, visual.radius, visual.fill, visual.border, 0.0);
    }

    /// Writes one line in the middle of an area, in the control's own font and size.
    pub fn text(&mut self, area: Area, text: &str, color: Color) {
        self.text_at(area, text, color, TextPlace::Center);
    }

    /// Writes text and says where it goes in the area.
    pub fn text_at(&mut self, area: Area, text: &str, color: Color, place: TextPlace) {
        let spec = TextSpec {
            text: text.into(),
            ..self.font.clone()
        };
        let max_width = match place {
            TextPlace::Start => Some(area.width),
            TextPlace::Center => None,
        };
        let shaped = self.cache.shape(self.engine, &spec, max_width);
        let origin = match place {
            TextPlace::Start => Point::new(area.x, area.y),
            TextPlace::Center => {
                let center = area.center();
                Point::new(
                    center.x - shaped.size.width / 2.0,
                    center.y - shaped.size.height / 2.0,
                )
            }
        };
        self.list.push(Primitive::Text {
            origin: self.move_point(origin),
            text: shaped,
            zoom: self.zoom,
            color: color.alpha(color.opacity * self.opacity),
            clip: self.clip,
        });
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
        self.list.push(Primitive::Image {
            image: image.clone(),
            area: self.move_area(area),
            radius: radius * self.zoom,
            opacity: self.opacity,
            clip: self.clip,
        });
    }

    /// The size of one physical pixel, for lines that should be as thin as the screen allows.
    pub fn pixel(&self) -> f32 {
        self.pixel
    }

    fn shape(&mut self, area: Area, radius: f32, fill: Fill, border: Border, blur: f32) {
        let fade = |color: Color| color.alpha(color.opacity * self.opacity);
        self.list.push(Primitive::Shape(Shape {
            area: self.move_area(area),
            clip: self.clip,
            fill: Fill {
                from: fade(fill.from),
                to: fade(fill.to),
                angle: fill.angle,
            },
            border: Border {
                width: border.width * self.zoom,
                color: fade(border.color),
            },
            radius: radius * self.zoom,
            blur: blur * self.zoom,
        }));
    }

    fn move_point(&self, point: Point) -> Point {
        let along = |value: f32, pivot: f32| pivot + (value - pivot) * self.zoom;
        Point::new(along(point.x, self.pivot.x), along(point.y, self.pivot.y))
    }

    fn move_area(&self, area: Area) -> Area {
        let corner = self.move_point(Point::new(area.x, area.y));
        Area::new(
            corner.x,
            corner.y,
            area.width * self.zoom,
            area.height * self.zoom,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn images_check_their_size() {
        assert!(Image::from_rgba(2, 2, vec![0; 16]).is_ok());
        let error = Image::from_rgba(2, 2, vec![0; 15]).expect_err("one byte is missing");
        assert_eq!(
            error,
            WrongPixelCount {
                expected: 16,
                given: 15
            }
        );
    }

    #[test]
    fn huge_image_sizes_are_refused() {
        assert!(Image::from_rgba(u32::MAX, u32::MAX, Vec::new()).is_err());
    }
}
