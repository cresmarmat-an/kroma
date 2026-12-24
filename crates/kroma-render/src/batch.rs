//! Turns a frame's list of things into numbers the GPU reads, in as few draw calls as possible.

use std::ops::Range;

use kroma_core::color::{CLEAR, Color};
use kroma_core::geometry::{Area, Point};
use kroma_core::paint::{Primitive, Shape};
use kroma_core::text::{ShapedText, TextEngine};

use crate::atlas::{Atlas, Full, GlyphKey, SHIFTS, Spot};

/// Numbers per instance: seven groups of four, in the order the shader lists them.
const NUMBERS: usize = 28;
pub(crate) const INSTANCE_BYTES: u64 = (NUMBERS * size_of::<f32>()) as u64;

/// The kinds the shader knows.
#[derive(Clone, Copy)]
enum Kind {
    Shape = 0,
    Letter = 1,
    ColoredLetter = 2,
    Picture = 3,
}

/// Instances that share their textures, so one draw call covers them.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Batch {
    /// The picture to bind. Without one, the colored letters are bound.
    pub picture: Option<u64>,
    pub instances: Range<u32>,
}

/// Everything one frame sends to the GPU.
#[derive(Default)]
pub(crate) struct Batches {
    pub bytes: Vec<u8>,
    pub batches: Vec<Batch>,
}

struct Instance {
    area: Area,
    clip: Area,
    colors: [Color; 3],
    radius: f32,
    border_width: f32,
    blur: f32,
    kind: Kind,
    source: [f32; 4],
}

impl Batches {
    /// Rebuilds the lists. Fails when the letters don't fit the atlas, which then has to grow.
    pub fn fill(
        &mut self,
        primitives: &[Primitive],
        scale: f32,
        letters: &mut Letters,
    ) -> Result<(), Full> {
        self.bytes.clear();
        self.batches.clear();
        for primitive in primitives {
            match primitive {
                Primitive::Shape(shape) => self.shape(shape, scale),
                Primitive::Text {
                    text,
                    origin,
                    zoom,
                    color,
                    clip,
                } => {
                    let place = TextPlace {
                        origin: Point::new(origin.x * scale, origin.y * scale),
                        zoom: *zoom,
                        color: *color,
                        clip: physical(*clip, scale),
                    };
                    self.text(text, &place, letters)?;
                }
                Primitive::Image {
                    image,
                    area,
                    radius,
                    opacity,
                    clip,
                } => {
                    let instance = Instance {
                        area: physical(*area, scale),
                        clip: physical(*clip, scale),
                        colors: [CLEAR.alpha(*opacity), CLEAR, CLEAR],
                        radius: radius * scale,
                        border_width: 0.0,
                        blur: 0.0,
                        kind: Kind::Picture,
                        source: [0.0, 0.0, 1.0, 1.0],
                    };
                    self.push(&instance, Some(image.id()));
                }
            }
        }
        Ok(())
    }

    fn shape(&mut self, shape: &Shape, scale: f32) {
        let angle = shape.fill.angle.to_radians();
        let instance = Instance {
            area: physical(shape.area, scale),
            clip: physical(shape.clip, scale),
            colors: [shape.fill.from, shape.fill.to, shape.border.color],
            radius: shape.radius * scale,
            // A line thinner than a pixel would flicker, so it gets a whole one.
            border_width: if shape.border.width > 0.0 {
                (shape.border.width * scale).max(1.0)
            } else {
                0.0
            },
            blur: shape.blur * scale,
            kind: Kind::Shape,
            source: [angle.cos(), angle.sin(), 0.0, 0.0],
        };
        self.push(&instance, None);
    }

    fn text(
        &mut self,
        text: &ShapedText,
        place: &TextPlace,
        letters: &mut Letters,
    ) -> Result<(), Full> {
        for run in &text.runs {
            for glyph in &run.glyphs {
                let x = place.origin.x + glyph.x * place.zoom;
                // Letters always stand on a whole pixel. A blurry baseline is what looks cheap.
                let y = (place.origin.y + glyph.y * place.zoom).round();
                let steps = (x * f32::from(SHIFTS)).round() as i64;
                let shift = steps.rem_euclid(i64::from(SHIFTS)) as u8;
                let column = steps.div_euclid(i64::from(SHIFTS)) as f32;
                let key = GlyphKey {
                    font: run.font,
                    size: run.size.to_bits(),
                    glyph: glyph.id,
                    shift,
                };
                let Some(spot) = letters.atlas.spot(letters.queue, letters.engine, key)? else {
                    continue;
                };
                self.push(&letter(&spot, Point::new(column, y), place), None);
            }
        }
        Ok(())
    }

    fn push(&mut self, instance: &Instance, picture: Option<u64>) {
        let Instance {
            area,
            clip,
            colors,
            source,
            ..
        } = instance;
        if area.width <= 0.0 || area.height <= 0.0 || clip.width <= 0.0 || clip.height <= 0.0 {
            return;
        }
        let index = (self.bytes.len() as u64 / INSTANCE_BYTES) as u32;
        let numbers = [
            [area.x, area.y, area.width, area.height],
            [clip.x, clip.y, clip.right(), clip.bottom()],
            channels(colors[0]),
            channels(colors[1]),
            channels(colors[2]),
            [
                instance.radius,
                instance.border_width,
                instance.blur,
                instance.kind as u8 as f32,
            ],
            *source,
        ];
        self.bytes.extend(
            numbers
                .as_flattened()
                .iter()
                .flat_map(|number| number.to_ne_bytes()),
        );

        // Shapes and plain letters never look at the picture, so they fit in any batch.
        let picks_texture = matches!(instance.kind, Kind::ColoredLetter | Kind::Picture);
        match self.batches.last_mut() {
            Some(last) if !picks_texture || last.picture == picture => {
                last.instances.end = index + 1;
            }
            _ => self.batches.push(Batch {
                picture,
                instances: index..index + 1,
            }),
        }
    }
}

/// What it takes to turn text into pictures of letters.
pub(crate) struct Letters<'a> {
    pub atlas: &'a mut Atlas,
    pub queue: &'a wgpu::Queue,
    pub engine: &'a mut dyn TextEngine,
}

struct TextPlace {
    origin: Point,
    zoom: f32,
    color: Color,
    clip: Area,
}

fn letter(spot: &Spot, corner: Point, place: &TextPlace) -> Instance {
    let area = Area::new(
        corner.x + spot.left * place.zoom,
        corner.y - spot.top * place.zoom,
        spot.width * place.zoom,
        spot.height * place.zoom,
    );
    Instance {
        area,
        clip: place.clip,
        colors: [place.color, CLEAR, CLEAR],
        radius: 0.0,
        border_width: 0.0,
        blur: 0.0,
        kind: if spot.colored {
            Kind::ColoredLetter
        } else {
            Kind::Letter
        },
        source: spot.texture,
    }
}

fn physical(area: Area, scale: f32) -> Area {
    Area::new(
        area.x * scale,
        area.y * scale,
        area.width * scale,
        area.height * scale,
    )
}

fn channels(color: Color) -> [f32; 4] {
    [color.red, color.green, color.blue, color.opacity]
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Area = Area::new(0.0, 0.0, 10.0, 10.0);

    fn instance(kind: Kind) -> Instance {
        Instance {
            area: AREA,
            clip: AREA,
            colors: [CLEAR; 3],
            radius: 0.0,
            border_width: 0.0,
            blur: 0.0,
            kind,
            source: [0.0; 4],
        }
    }

    #[test]
    fn only_a_new_picture_starts_a_new_batch() {
        let mut batches = Batches::default();
        for (kind, picture) in [
            (Kind::Shape, None),
            (Kind::Letter, None),
            (Kind::Picture, Some(1)),
            (Kind::Shape, None),
            (Kind::Picture, Some(1)),
            (Kind::Picture, Some(2)),
        ] {
            batches.push(&instance(kind), picture);
        }
        let expected = [
            Batch {
                picture: None,
                instances: 0..2,
            },
            Batch {
                picture: Some(1),
                instances: 2..5,
            },
            Batch {
                picture: Some(2),
                instances: 5..6,
            },
        ];
        assert_eq!(batches.batches, expected);
        assert_eq!(batches.bytes.len() as u64, 6 * INSTANCE_BYTES);
    }

    #[test]
    fn empty_and_hidden_things_are_skipped() {
        let mut batches = Batches::default();
        batches.push(
            &Instance {
                area: Area::default(),
                ..instance(Kind::Shape)
            },
            None,
        );
        batches.push(
            &Instance {
                clip: Area::default(),
                ..instance(Kind::Shape)
            },
            None,
        );
        assert!(batches.batches.is_empty());
    }
}
