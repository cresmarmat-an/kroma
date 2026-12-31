//! Turns a frame's list of things into numbers the GPU reads, in as few draw calls as possible.

use std::ops::Range;

use kroma_core::color::{CLEAR, Color};
use kroma_core::fill::Fill;
use kroma_core::geometry::{Area, Point};
use kroma_core::paint::{Drawing, Primitive, Shape};
use kroma_core::path::Path;
use kroma_core::shader::{Inputs, Shader};
use kroma_core::style::Blend;
use kroma_core::text::{ShapedText, TextEngine};

use crate::atlas::{Atlas, Full, GlyphKey, SHIFTS, Spot};
use crate::gradient::{Gradients, Paint, channels};
use crate::mask::{Cover, Job};
use crate::pipeline::Detail;
use crate::shades::{Blocks, Shades, program_of};
use crate::space::Space;

/// Numbers per instance: groups of four, in the order the shader lists them.
const NUMBERS: usize = 44;
pub(crate) const INSTANCE_BYTES: u64 = (NUMBERS * size_of::<f32>()) as u64;

/// The kinds the shader knows.
#[derive(Clone, Copy)]
enum Kind {
    Shape = 0,
    Letter = 1,
    ColoredLetter = 2,
    Picture = 3,
    Mask = 4,
    Cutout = 5,
    /// Filled by a program of the app, which has a GPU program of its own.
    Shade = 6,
    /// One color for every pixel. Only its own version of the program is asked to draw it.
    Flat = 7,
}

/// Physical pixels around what a program looks at that are kept too, for smooth edges.
const CAPTURE_MARGIN: f32 = 4.0;

/// The shader gets the kind and the course of the gradient in one number, this far apart.
const COURSE_STEP: f32 = 8.0;

/// Instances that share their textures, so one draw call covers them.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Batch {
    /// The picture to bind. Without one, the colored letters are bound.
    pub picture: Option<u64>,
    /// Which version of the GPU program draws it.
    pub detail: Detail,
    /// How it mixes with what is behind it.
    pub blend: Blend,
    /// Which block a program of the app reads, if it is one that draws.
    pub shade: Option<usize>,
    pub instances: Range<u32>,
}

/// Everything one frame sends to the GPU.
#[derive(Default)]
pub(crate) struct Batches {
    pub bytes: Vec<u8>,
    pub batches: Vec<Batch>,
    pub gradients: Gradients,
    pub blocks: Blocks,
    /// Before which batches the picture so far is kept, for programs that look behind them.
    pub captures: Vec<usize>,
    /// The part of the window that those look at.
    pub looked_at: Option<Area>,
    /// What was drawn since it was last kept, or nothing if it never was.
    fresh: Option<Vec<Area>>,
}

/// One thing to draw. Lengths are physical pixels, before it is turned.
struct Instance {
    kind: Kind,
    area: Area,
    paint: Paint,
    border_color: Color,
    radius: f32,
    border_width: f32,
    blur: f32,
    /// The part of a texture to show.
    source: [f32; 4],
}

impl Instance {
    fn new(kind: Kind, area: Area, paint: Paint) -> Self {
        Self {
            kind,
            area,
            paint,
            border_color: CLEAR,
            radius: 0.0,
            border_width: 0.0,
            blur: 0.0,
            source: WHOLE,
        }
    }

    fn is_rich(&self) -> bool {
        matches!(self.kind, Kind::Mask | Kind::Cutout | Kind::Shade) || self.paint.is_rich()
    }
}

/// The least pixels for which it pays to change to the version for one color and back.
const WORTH_CHANGING: f32 = 100_000.0;

const WHOLE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];

/// What shows through a mask.
enum Ink {
    Paint(Paint),
    /// The picture with this number, and how it lies behind the mask.
    Picture(Paint, u64),
    /// The program of the app that reads this block, and what it is stretched over.
    Shade(Paint, usize),
}

/// What an instance reads that others may not.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Reads {
    Nothing,
    /// The picture with this number, or the colored letters.
    Picture(Option<u64>),
    /// The block with this place in the list.
    Block(usize),
}

/// How an instance is turned, and where it may show.
struct Place {
    space: Space,
    clip: Area,
    clip_radius: f32,
    clip_space: Space,
    window: Area,
    scale: f32,
    blend: Blend,
}

impl Place {
    fn new(primitive: &Primitive, Screen { scale, window }: Screen) -> Self {
        let clip = &primitive.clip;
        let clip_space = Space::new(&clip.transform, scale);
        Self {
            space: Space::new(&primitive.transform, scale),
            clip: clip_space.area(clip.area),
            clip_radius: clip.radius * clip_space.zoom,
            clip_space,
            window,
            scale,
            blend: primitive.blend,
        }
    }

    fn is_rich(&self) -> bool {
        self.space.is_turned() || self.clip_space.is_turned() || self.clip_radius > 0.0
    }

    /**
        The middle of a box, where every pixel has the same color, if that is many pixels. It is
        away from corners, borders and soft edges, and ends between pixels.
    */
    fn middle(&self, instance: &Instance) -> Option<Area> {
        let is_box = matches!(instance.kind, Kind::Shape) && instance.paint.is_solid();
        if !is_box || instance.blur > 0.0 || self.is_rich() {
            return None;
        }
        let edge = instance.radius.max(instance.border_width.ceil());
        let inside = instance.area.grow(-edge).intersect(self.clip);
        let inside = inside.intersect(self.window);
        let (left, top) = (inside.x.ceil(), inside.y.ceil());
        let width = inside.right().floor() - left;
        let height = inside.bottom().floor() - top;
        let is_worth_it = width > 0.0 && height > 0.0 && width * height >= WORTH_CHANGING;
        is_worth_it.then(|| Area::new(left, top, width, height))
    }

    /// What is left to show around a part in the middle.
    fn around(&self, middle: Area) -> [Area; 4] {
        let clip = self.clip;
        let across = |top: f32, bottom: f32| Area::new(clip.x, top, clip.width, bottom - top);
        let beside = |left: f32, right: f32| Area::new(left, middle.y, right - left, middle.height);
        [
            across(clip.y, middle.y),
            beside(clip.x, middle.x),
            beside(middle.right(), clip.right()),
            across(middle.bottom(), clip.bottom()),
        ]
    }

    /// The version of the GPU program that something here needs.
    fn detail(&self, instance: &Instance) -> Detail {
        if instance.is_rich() || self.is_rich() {
            Detail::Rich
        } else if matches!(instance.kind, Kind::Flat) {
            Detail::Flat
        } else {
            Detail::Plain
        }
    }

    /// The pixels that can show, seen from the turned drawing.
    fn visible(&self) -> Area {
        let shown = self.clip_space.on_screen(self.clip).intersect(self.window);
        self.space.before_turning(shown)
    }
}

/// What is the same for everything in a frame.
#[derive(Clone, Copy)]
pub(crate) struct Screen {
    /// Physical pixels in one logical pixel.
    pub scale: f32,
    /// The whole window in physical pixels.
    pub window: Area,
}

impl Batches {
    /**
        Rebuilds the lists. When something doesn't fit the atlas, they end right before it, and the
        answer says how many things they hold.
    */
    pub fn fill(
        &mut self,
        primitives: &[Primitive],
        screen: Screen,
        tools: &mut Tools,
    ) -> Result<(), Stuck> {
        self.bytes.clear();
        self.batches.clear();
        self.gradients.clear();
        self.blocks.clear();
        self.captures.clear();
        self.fresh = None;
        self.looked_at = None;
        for (done, primitive) in primitives.iter().enumerate() {
            let (bytes, batches) = (self.bytes.len(), self.batches.len());
            let last = self.batches.last().cloned();
            if let Err(full) = self.add(primitive, screen, tools) {
                // Half of a text may be in the lists already.
                self.bytes.truncate(bytes);
                self.batches.truncate(batches);
                self.captures.retain(|&capture| capture <= batches);
                if let (Some(batch), Some(before)) = (self.batches.last_mut(), last) {
                    *batch = before;
                }
                return Err(Stuck { done, full });
            }
        }
        Ok(())
    }

    fn add(
        &mut self,
        primitive: &Primitive,
        screen: Screen,
        tools: &mut Tools,
    ) -> Result<(), Full> {
        let place = Place::new(primitive, screen);
        match &primitive.drawing {
            Drawing::Shape(shape) => self.shape(shape, &place),
            Drawing::Text {
                text,
                origin,
                fill,
                colors,
            } => self.text(text, *origin, (fill, colors), &place, tools)?,
            Drawing::Path { path, stroke, fill } => {
                if !fill.is_invisible() {
                    let paint = self.gradients.paint(fill, || path.bounds(), &place.space);
                    let cover = stroke.map_or(Cover::Inside, Cover::Line);
                    self.mask(path, cover, Ink::Paint(paint), &place, tools)?;
                }
            }
            Drawing::Shadow { path, color, blur } => {
                let fill = Fill::from(*color);
                let paint = self.gradients.paint(&fill, || path.bounds(), &place.space);
                let ink = Ink::Paint(paint);
                self.mask(path, Cover::Shadow(*blur), ink, &place, tools)?;
            }
            Drawing::Image {
                image,
                area,
                radius,
                opacity,
            } => {
                let area = place.space.area(*area);
                let instance = Instance {
                    radius: radius * place.space.zoom,
                    ..Instance::new(Kind::Picture, area, Paint::picture(area, *opacity))
                };
                self.push(&instance, &place, Reads::Picture(Some(image.id())));
            }
            Drawing::Cutout {
                image,
                area,
                path,
                opacity,
            } => {
                let paint = Paint::picture(place.space.area(*area), *opacity);
                self.mask(
                    path,
                    Cover::Inside,
                    Ink::Picture(paint, image.id()),
                    &place,
                    tools,
                )?;
            }
            Drawing::Capture { area, reach } => self.capture(*area, *reach, &place),
            Drawing::Shade {
                path,
                shader,
                inputs,
                time,
                opacity,
            } => {
                let area = inputs.area().unwrap_or_else(|| path.bounds());
                let ink = if tools
                    .shades
                    .is_broken(program_of(shader, inputs), place.blend)
                {
                    Ink::Paint(self.gradients.paint(&BROKEN.into(), || area, &place.space))
                } else {
                    let block = self.shade(shader, inputs, area, &place, *time);
                    let paint = Paint::picture(place.space.area(area), *opacity);
                    Ink::Shade(paint, block)
                };
                self.mask(path, Cover::Inside, ink, &place, tools)?;
            }
        }
        Ok(())
    }

    /// Keeps the picture so far, unless nothing changed since the last time where it matters.
    fn capture(&mut self, area: Area, reach: f32, place: &Place) {
        let around = place.space.on_screen(place.space.area(area));
        // A look into the distance ends at the edge of the window.
        let most = place.window.width.max(place.window.height);
        let around = around.grow((reach * place.space.zoom).min(most) + CAPTURE_MARGIN);
        let around = around.intersect(place.window);
        if around.width <= 0.0 || around.height <= 0.0 {
            return;
        }
        let is_there = |areas: &Vec<Area>| {
            !areas.iter().any(|area| {
                let both = area.intersect(around);
                both.width > 0.0 && both.height > 0.0
            })
        };
        let before = self.looked_at.unwrap_or(around);
        let ends = |area: Area| {
            [
                Point::new(area.x, area.y),
                Point::new(area.right(), area.bottom()),
            ]
        };
        self.looked_at = Some(Area::around([ends(before), ends(around)].as_flattened()));
        if !self.fresh.as_ref().is_some_and(is_there) {
            self.captures.push(self.batches.len());
            self.fresh = Some(Vec::new());
        }
    }

    fn shade(
        &mut self,
        shader: &Shader,
        inputs: &Inputs,
        area: Area,
        place: &Place,
        time: f32,
    ) -> usize {
        let program = program_of(shader, inputs);
        self.blocks
            .add(program, inputs, area, place.space.zoom, time)
    }

    fn shape(&mut self, shape: &Shape, place: &Place) {
        let zoom = place.space.zoom;
        let paint = self
            .gradients
            .paint(&shape.fill, || shape.area, &place.space);
        let instance = Instance {
            border_color: shape.border.color,
            radius: shape.radius * zoom,
            // A line thinner than a pixel would flicker, so it gets a whole one.
            border_width: if shape.border.width > 0.0 {
                (shape.border.width * zoom).max(1.0)
            } else {
                0.0
            },
            blur: shape.blur * zoom,
            ..Instance::new(Kind::Shape, place.space.area(shape.area), paint)
        };
        let Some(middle) = place.middle(&instance) else {
            self.push(&instance, place, Reads::Nothing);
            return;
        };
        let flat = Instance::new(Kind::Flat, middle, instance.paint);
        self.push(&flat, place, Reads::Nothing);
        for clip in place.around(middle) {
            self.push(&instance, &Place { clip, ..*place }, Reads::Nothing);
        }
    }

    fn mask(
        &mut self,
        path: &Path,
        cover: Cover,
        ink: Ink,
        place: &Place,
        tools: &mut Tools,
    ) -> Result<(), Full> {
        let space = &place.space;
        let job = Job::new(path, cover, space.zoom, place.visible(), |point| {
            space.point(point)
        });
        let Some(job) = job else {
            return Ok(());
        };
        let (kind, paint, reads) = match ink {
            Ink::Paint(paint) => (Kind::Mask, paint, Reads::Nothing),
            Ink::Picture(paint, picture) => (Kind::Cutout, paint, Reads::Picture(Some(picture))),
            Ink::Shade(paint, block) => (Kind::Shade, paint, Reads::Block(block)),
        };
        let is_straight = !space.is_turned();
        let patches = tools.atlas.mask(tools.queue, &job, is_straight)?;
        for patch in patches.iter() {
            let piece = &patch.piece;
            let area = if patches.len() == 1 && !job.is_exact() {
                job.region
            } else {
                Area::new(
                    job.region.x + piece.left as f32,
                    job.region.y + piece.top as f32,
                    piece.width as f32,
                    piece.height as f32,
                )
            };
            let instance = Instance {
                source: patch.texture,
                ..Instance::new(kind, area, paint)
            };
            self.push(&instance, place, reads);
        }
        Ok(())
    }

    fn text(
        &mut self,
        text: &ShapedText,
        origin: Point,
        (fill, colors): (&Fill, &[Option<Color>]),
        place: &Place,
        tools: &mut Tools,
    ) -> Result<(), Full> {
        let area = Area::new(origin.x, origin.y, text.size.width, text.size.height);
        let whole = self.gradients.paint(fill, || area, &place.space);
        let corner = place.space.point(origin);
        // Letters are shaped at the size of the window, so only what comes on top is left.
        let zoom = place.space.zoom / place.scale;
        let drawn = drawn_zoom(zoom);
        let turned = place.space.is_turned();
        for run in &text.runs {
            let color = run.piece.and_then(|piece| *colors.get(piece)?);
            let paint = color.map_or(whole, |color| {
                self.gradients.paint(&color.into(), || area, &place.space)
            });
            for glyph in &run.glyphs {
                let at = Point::new(corner.x + glyph.x * zoom, corner.y + glyph.y * zoom);
                let (at, shift) = if turned { (at, 0) } else { settle(at) };
                let key = GlyphKey {
                    font: run.font,
                    size: (run.size * drawn).to_bits(),
                    glyph: glyph.id,
                    shift,
                };
                if let Some(spot) = tools.atlas.letter(tools.queue, tools.engine, key)? {
                    let reads = if spot.colored {
                        Reads::Picture(None)
                    } else {
                        Reads::Nothing
                    };
                    self.push(&letter(&spot, at, zoom / drawn, paint), place, reads);
                }
            }
        }
        Ok(())
    }

    fn push(&mut self, instance: &Instance, place: &Place, reads: Reads) {
        let Instance { area, paint, .. } = instance;
        let clip = place.clip;
        if area.width <= 0.0 || area.height <= 0.0 || clip.width <= 0.0 || clip.height <= 0.0 {
            return;
        }
        if let Some(fresh) = &mut self.fresh {
            let reach = instance.blur * 1.5 + 1.0;
            let shown = place.space.on_screen(area.grow(reach));
            fresh.push(shown.intersect(place.clip_space.on_screen(clip)));
        }
        let index = (self.bytes.len() as u64 / INSTANCE_BYTES) as u32;
        let [a, b, c] = paint.details;
        let frame = paint.frame;
        let numbers: [[f32; 4]; NUMBERS / 4] = [
            [area.x, area.y, area.width, area.height],
            [clip.x, clip.y, clip.width, clip.height],
            paint.from,
            paint.to,
            channels(instance.border_color),
            [
                instance.radius,
                instance.border_width,
                instance.blur,
                instance.kind as u8 as f32 + paint.course * COURSE_STEP,
            ],
            instance.source,
            [frame.x, frame.y, frame.width, frame.height],
            [a, b, c, place.clip_radius],
            place.space.numbers(),
            place.clip_space.numbers(),
        ];
        self.bytes.extend(
            numbers
                .as_flattened()
                .iter()
                .flat_map(|number| number.to_ne_bytes()),
        );

        let detail = place.detail(instance);
        let (picture, shade) = match reads {
            Reads::Nothing => (None, None),
            Reads::Picture(picture) => (picture, None),
            Reads::Block(block) => (None, Some(block)),
        };
        // Whatever reads no picture fits in any batch, and the full version draws plain things too.
        let was_kept = self.captures.last() == Some(&self.batches.len());
        let fits = |last: &Batch| {
            !was_kept
                && last.blend == place.blend
                && last.shade == shade
                && (reads == Reads::Nothing || last.picture == picture)
                && (detail == last.detail || (detail, last.detail) == (Detail::Plain, Detail::Rich))
        };
        match self.batches.last_mut() {
            Some(last) if fits(last) => last.instances.end = index + 1,
            _ => self.batches.push(Batch {
                picture,
                detail,
                blend: place.blend,
                shade,
                instances: index..index + 1,
            }),
        }
    }
}

/// What it takes to turn text and paths into pictures of them.
pub(crate) struct Tools<'a> {
    pub atlas: &'a mut Atlas,
    pub queue: &'a wgpu::Queue,
    pub engine: &'a mut dyn TextEngine,
    pub shades: &'a Shades,
}

/// What a shape looks like whose program has a mistake in it. Nobody can miss it.
const BROKEN: Color = Color {
    red: 1.0,
    green: 0.0,
    blue: 1.0,
    opacity: 1.0,
};

/// The atlas had no room for something.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Stuck {
    /// How many things came before it and are in the lists.
    pub done: usize,
    pub full: Full,
}

/// Four sizes between a letter and one twice as large.
const SIZES_PER_DOUBLING: f32 = 4.0;

/**
    The zoom at which letters are drawn anew. Between two of these they are stretched a little,
    so growing text doesn't need new pictures for every frame, and large text is still sharp.
*/
fn drawn_zoom(zoom: f32) -> f32 {
    ((zoom.log2() * SIZES_PER_DOUBLING).round() / SIZES_PER_DOUBLING).exp2()
}

/**
    Moves a letter to the nearest place it is drawn for: a whole pixel, and a number of quarters to
    the right of it. A baseline between two pixels is blurry, which is what looks cheap.
*/
fn settle(at: Point) -> (Point, u8) {
    let steps = (at.x * f32::from(SHIFTS)).round() as i64;
    let shift = steps.rem_euclid(i64::from(SHIFTS)) as u8;
    let column = steps.div_euclid(i64::from(SHIFTS)) as f32;
    (Point::new(column, at.y.round()), shift)
}

fn letter(spot: &Spot, at: Point, stretch: f32, paint: Paint) -> Instance {
    let area = Area::new(
        at.x + spot.left * stretch,
        at.y - spot.top * stretch,
        spot.width * stretch,
        spot.height * stretch,
    );
    let kind = if spot.colored {
        Kind::ColoredLetter
    } else {
        Kind::Letter
    };
    Instance {
        source: spot.texture,
        ..Instance::new(kind, area, paint)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kroma_core::color::WHITE;
    use kroma_core::paint::Clip;
    use kroma_core::transform::STILL;

    const AREA: Area = Area::new(0.0, 0.0, 10.0, 10.0);
    const SCREEN: Screen = Screen {
        scale: 1.0,
        window: AREA,
    };

    fn place(clip: Area) -> Place {
        let primitive = Primitive {
            drawing: Drawing::Shape(Shape {
                area: AREA,
                fill: WHITE.into(),
                border: kroma_core::style::Border::default(),
                radius: 0.0,
                blur: 0.0,
            }),
            transform: STILL,
            clip: Clip {
                area: clip,
                radius: 0.0,
                transform: STILL,
            },
            blend: Blend::Normal,
        };
        Place::new(&primitive, SCREEN)
    }

    fn instance(kind: Kind, area: Area) -> Instance {
        Instance::new(kind, area, Paint::picture(AREA, 1.0))
    }

    #[test]
    fn only_a_new_picture_or_a_rich_thing_starts_a_new_batch() {
        let mut batches = Batches::default();
        for (kind, picture) in [
            (Kind::Shape, None),
            (Kind::Letter, None),
            (Kind::Picture, Some(1)),
            (Kind::Mask, None),
            (Kind::Cutout, Some(1)),
            (Kind::Picture, Some(2)),
        ] {
            let reads = picture.map_or(Reads::Nothing, |id| Reads::Picture(Some(id)));
            batches.push(&instance(kind, AREA), &place(AREA), reads);
        }
        let batch = |picture, detail, instances| Batch {
            picture,
            detail,
            blend: Blend::Normal,
            shade: None,
            instances,
        };
        let expected = [
            batch(None, Detail::Plain, 0..2),
            batch(Some(1), Detail::Plain, 2..3),
            batch(None, Detail::Rich, 3..4),
            batch(Some(1), Detail::Rich, 4..5),
            batch(Some(2), Detail::Plain, 5..6),
        ];
        assert_eq!(batches.batches, expected);
        assert_eq!(batches.bytes.len() as u64, 6 * INSTANCE_BYTES);
    }

    #[test]
    fn the_middle_of_a_large_box_is_one_color() {
        let window = Area::new(0.0, 0.0, 800.0, 600.0);
        let place = Place {
            window,
            clip: window,
            ..place(AREA)
        };
        let solid = Paint::picture(AREA, 1.0);
        let gradient = Paint {
            course: 1.0,
            ..solid
        };
        let shape = |area| Instance::new(Kind::Shape, area, solid);
        let card = Instance {
            radius: 8.0,
            border_width: 1.5,
            ..shape(Area::new(10.5, 10.0, 700.0, 500.0))
        };
        let soft = Instance {
            blur: 4.0,
            ..shape(window)
        };
        for (instance, middle) in [
            (shape(window), Some(window)),
            (shape(window.grow(0.4)), Some(window)),
            (card, Some(Area::new(19.0, 18.0, 683.0, 484.0))),
            (soft, None),
            (shape(AREA), None),
            (Instance::new(Kind::Shape, window, gradient), None),
            (Instance::new(Kind::Mask, window, solid), None),
        ] {
            assert_eq!(place.middle(&instance), middle, "{:?}", instance.area);
        }

        let middle = Area::new(100.0, 50.0, 400.0, 300.0);
        let pixels = |area: &Area| area.width * area.height;
        let around: f32 = place.around(middle).iter().map(pixels).sum();
        assert_eq!(around + pixels(&middle), pixels(&window));
    }

    #[test]
    fn each_use_of_a_program_gets_a_batch_of_its_own() {
        let mut batches = Batches::default();
        for reads in [
            Reads::Block(0),
            Reads::Block(0),
            Reads::Block(1),
            Reads::Nothing,
        ] {
            let kind = match reads {
                Reads::Block(_) => Kind::Shade,
                _ => Kind::Mask,
            };
            batches.push(&instance(kind, AREA), &place(AREA), reads);
        }
        let shades: Vec<_> = batches.batches.iter().map(|batch| batch.shade).collect();
        assert_eq!(shades, [Some(0), Some(1), None]);
        assert_eq!(batches.batches[0].instances, 0..2);
    }

    #[test]
    fn empty_and_hidden_things_are_skipped() {
        let mut batches = Batches::default();
        batches.push(
            &instance(Kind::Shape, Area::default()),
            &place(AREA),
            Reads::Nothing,
        );
        batches.push(
            &instance(Kind::Shape, AREA),
            &place(Area::default()),
            Reads::Nothing,
        );
        assert!(batches.batches.is_empty());
    }

    #[test]
    fn glass_beside_glass_shares_one_picture_of_what_is_behind() {
        let screen = Screen {
            scale: 1.0,
            window: Area::new(0.0, 0.0, 200.0, 100.0),
        };
        let place = Place {
            window: screen.window,
            clip: screen.window,
            ..place(AREA)
        };
        let mut batches = Batches::default();
        let (left, right) = (
            Area::new(10.0, 10.0, 60.0, 60.0),
            Area::new(120.0, 10.0, 60.0, 60.0),
        );
        for area in [left, right, left] {
            batches.capture(area, 10.0, &place);
            batches.push(&instance(Kind::Shape, area), &place, Reads::Nothing);
        }
        // What is drawn on the left only matters to what looks at the left again.
        assert_eq!(batches.captures, [0, 1]);
        assert_eq!(batches.batches.len(), 2);
        let seen = batches.looked_at.expect("something looks behind");
        assert!(seen.x <= 0.1 && seen.right() >= 190.0);
        batches.capture(Area::new(500.0, 0.0, 10.0, 10.0), 0.0, &place);
        assert_eq!(batches.captures.len(), 2, "that is outside the window");
    }

    #[test]
    fn letters_are_drawn_anew_only_when_much_larger() {
        for (zoom, drawn) in [(1.0, 1.0), (0.95, 1.0), (1.05, 1.0), (2.0, 2.0), (0.5, 0.5)] {
            assert_eq!(drawn_zoom(zoom), drawn, "{zoom}");
        }
    }

    #[test]
    fn letters_settle_on_quarters_of_a_pixel() {
        assert_eq!(settle(Point::new(3.3, 7.6)), (Point::new(3.0, 8.0), 1));
        assert_eq!(settle(Point::new(-0.25, 0.0)), (Point::new(-1.0, 0.0), 3));
    }
}
