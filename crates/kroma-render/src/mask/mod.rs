//! Turns paths into masks: pictures that only say how much of each pixel is covered.

mod inside;
mod line;
mod pieces;
mod soft;
mod tiles;

use std::hash::{DefaultHasher, Hash, Hasher};

use kroma_core::geometry::{Area, Point};
use kroma_core::path::{Corners, Path, Step, Stroke};

pub(crate) use pieces::{Look, Piece};
pub(crate) use tiles::Tile;

/// Corners of a path are kept to this part of a pixel. Finer steps would not be visible.
const STEPS_PER_PIXEL: f32 = 32.0;
/// A mask larger than this on one side is drawn smaller and stretched.
const LARGEST_SIDE: f32 = 2000.0;
/// Room for the soft edge.
const MARGIN: f32 = 1.0;
/// A softer mask than this, in pixels, is drawn smaller and stretched. Nobody can tell.
const SOFTEST: f32 = 2.5;

/// What a mask shows of a path.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Cover {
    /// Everything inside it.
    Inside,
    /// A line along it.
    Line(Stroke),
    /// Its shadow. How far it is blurred is in logical pixels, as design tools say it.
    Shadow(f32),
}

/// A path at its size on the screen, cut down to the part that shows.
pub(crate) struct Job {
    /// The pixels it covers. Always whole ones.
    pub region: Area,
    /// Two jobs with the same key give the same mask.
    pub key: u64,
    path: Path,
    cover: Cover,
    /// Mask pixels in one screen pixel. 1 except for huge paths and soft shadows.
    detail: f32,
}

/// Rows of coverage, from 0 to 255.
pub(crate) struct Mask {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Job {
    /**
        Plans the mask of a path. `place` takes its points to pixels, `scale` does the same for
        lengths, and `visible` is what the window shows. Nothing comes back when nothing
        of the path shows.
    */
    pub fn new(
        path: &Path,
        cover: Cover,
        scale: f32,
        visible: Area,
        place: impl Fn(Point) -> Point,
    ) -> Option<Self> {
        let path = path.clone().map(place);
        // One broken number would leave stripes across the whole mask.
        let whole = |point: Point| point.x.is_finite() && point.y.is_finite();
        if path.is_empty() || !path.steps().iter().flat_map(Step::points).all(whole) {
            return None;
        }
        let cover = cover.scaled(scale);
        let softness = cover.spread().map_or(1.0, |spread| SOFTEST / spread);
        // A stretched mask fades out at its edge, and that must not show at the window's.
        let hidden = (1.0 / softness.min(1.0)).ceil() - 1.0;
        let reach = MARGIN + cover.reach();
        let region = path.reach().grow(reach).intersect(visible.grow(hidden));
        let covered = whole_pixels(region);
        if covered.width <= 0.0 || covered.height <= 0.0 {
            return None;
        }
        let detail = (LARGEST_SIDE / covered.width.max(covered.height))
            .min(softness)
            .min(1.0);
        let path = path.map(|point| {
            let along = |value: f32| (value * detail * STEPS_PER_PIXEL).round() / STEPS_PER_PIXEL;
            Point::new(along(point.x - covered.x), along(point.y - covered.y))
        });
        let mut job = Self {
            region: covered,
            key: 0,
            path,
            cover: cover.scaled(detail),
            detail,
        };
        let (width, height) = job.size();
        // The last row and column of a smaller mask reach a little farther.
        job.region.width = width as f32 / detail;
        job.region.height = height as f32 / detail;
        job.key = job.fingerprint();
        Some(job)
    }

    /// Whether one pixel of the mask is one pixel of the screen.
    pub fn is_exact(&self) -> bool {
        self.detail == 1.0
    }

    /// The mask in squares that can be drawn one by one. Only for large shapes.
    pub fn tiles(&self) -> Option<Vec<Tile>> {
        let (width, height) = self.size();
        let is_large = width * height > pieces::SMALL as usize;
        (matches!(self.cover, Cover::Inside) && is_large).then(|| {
            let outline = self.path.outline(1.0);
            tiles::tiles(&outline, self.path.is_even_odd(), width, height)
        })
    }

    /// Draws the mask.
    pub fn draw(&self) -> Mask {
        let (width, height) = self.size();
        let is_even_odd = self.path.is_even_odd();
        let pixels = match &self.cover {
            Cover::Inside => inside::cover(&self.path.outline(1.0), is_even_odd, width, height),
            Cover::Line(stroke) => line::cover(&self.path.outline(1.0), stroke, width, height),
            Cover::Shadow(blur) => self.shadow(spread_of(*blur), width, height),
        };
        Mask {
            width: width as u32,
            height: height as u32,
            pixels,
        }
    }

    /// The shadow of the inside. What lies around the mask has a shadow in it too.
    fn shadow(&self, spread: f32, width: usize, height: usize) -> Vec<u8> {
        let around = (spread * soft::REACH).ceil() as usize;
        let (wide, high) = (width + around * 2, height + around * 2);
        let moved = self.path.clone().moved(around as f32, around as f32);
        let sharp = inside::cover(&moved.outline(1.0), moved.is_even_odd(), wide, high);
        let soft = soft::soften(&sharp, wide, high, spread);
        let rows = soft.chunks_exact(wide).skip(around).take(height);
        rows.flat_map(|row| &row[around..around + width])
            .copied()
            .collect()
    }

    fn size(&self) -> (usize, usize) {
        // Without the small excess, rounding could add a pixel to a whole number of them.
        let pixels = |length: f32| (length * self.detail - 1e-3).ceil().max(1.0) as usize;
        (pixels(self.region.width), pixels(self.region.height))
    }

    fn fingerprint(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.size().hash(&mut hasher);
        self.path.is_even_odd().hash(&mut hasher);
        for step in self.path.steps() {
            std::mem::discriminant(step).hash(&mut hasher);
            for point in step.points() {
                [point.x, point.y].map(f32::to_bits).hash(&mut hasher);
            }
        }
        match &self.cover {
            Cover::Inside => {}
            Cover::Line(stroke) => {
                stroke.width.to_bits().hash(&mut hasher);
                (stroke.ends, stroke.corners).hash(&mut hasher);
                let dashes = stroke
                    .dashes
                    .map(|(dash, space)| [dash, space].map(f32::to_bits));
                dashes.hash(&mut hasher);
            }
            Cover::Shadow(blur) => blur.to_bits().hash(&mut hasher),
        }
        hasher.finish()
    }
}

impl Cover {
    /// The same on a drawing that is `scale` times as large.
    fn scaled(self, scale: f32) -> Self {
        match self {
            Self::Inside => Self::Inside,
            Self::Line(stroke) => Self::Line(Stroke {
                width: stroke.width * scale,
                dashes: stroke
                    .dashes
                    .map(|(dash, space)| (dash * scale, space * scale)),
                ..stroke
            }),
            Self::Shadow(blur) => Self::Shadow(blur * scale),
        }
    }

    fn spread(self) -> Option<f32> {
        match self {
            Self::Shadow(blur) => Some(spread_of(blur)),
            Self::Inside | Self::Line(_) => None,
        }
    }

    /// How far it can stick out from the path.
    fn reach(self) -> f32 {
        match self {
            Self::Inside => 0.0,
            Self::Line(stroke) => line_reach(&stroke),
            Self::Shadow(blur) => spread_of(blur) * soft::REACH,
        }
    }
}

/// Design tools give the blur as the full width of the soft edge, which is two spreads.
fn spread_of(blur: f32) -> f32 {
    blur / 2.0
}

/// How far a line can stick out from its path.
fn line_reach(stroke: &Stroke) -> f32 {
    let half = stroke.width / 2.0;
    match stroke.corners {
        Corners::Round => half,
        Corners::Sharp => half * line::LONGEST_POINT,
    }
}

fn whole_pixels(area: Area) -> Area {
    let (left, top) = (area.x.floor(), area.y.floor());
    Area::new(
        left,
        top,
        area.right().ceil() - left,
        area.bottom().ceil() - top,
    )
}

/// From 0 to 1 into a byte.
fn byte(share: f32) -> u8 {
    (share * 255.0 + 0.5) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Area = Area::new(0.0, 0.0, 100.0, 100.0);

    fn job(path: &Path, cover: Cover) -> Option<Job> {
        Job::new(path, cover, 1.0, WINDOW, |point| point)
    }

    /// The pixel of a mask that lies at a place in the window.
    fn at(job: &Job, x: f32, y: f32) -> u8 {
        let mask = job.draw();
        let (column, row) = ((x - job.region.x) as u32, (y - job.region.y) as u32);
        mask.pixels[(row * mask.width + column) as usize]
    }

    #[test]
    fn moving_by_whole_pixels_keeps_the_mask() {
        let circle = Path::circle((20.3, 20.7), 9.0);
        let first = job(&circle, Cover::Inside).expect("it shows");
        let moved = job(&circle.clone().moved(5.0, 30.0), Cover::Inside).expect("it shows");
        assert_eq!(first.key, moved.key);
        assert_ne!(first.region, moved.region);
        let other = job(&circle.moved(0.5, 0.0), Cover::Inside).expect("it shows");
        assert_ne!(first.key, other.key);
    }

    #[test]
    fn only_what_shows_is_drawn() {
        let huge = Path::circle((50.0, 50.0), 1e6);
        let job = job(&huge, Cover::Inside).expect("it shows");
        assert_eq!(job.region, WINDOW);
        assert!(job.draw().pixels.iter().all(|&covered| covered == 255));
    }

    #[test]
    fn nothing_shows_outside_the_window_or_without_numbers() {
        assert!(job(&Path::circle((-50.0, 0.0), 10.0), Cover::Inside).is_none());
        assert!(job(&Path::circle((f32::NAN, 0.0), 10.0), Cover::Inside).is_none());
        assert!(job(&Path::new(), Cover::Inside).is_none());
    }

    #[test]
    fn shapes_and_lines_cover_what_they_should() {
        let square = Path::rounded(Area::new(10.0, 10.0, 20.0, 20.0), [0.0; 4]);
        let filled = job(&square, Cover::Inside).expect("it shows");
        assert_eq!((at(&filled, 10.5, 10.5), at(&filled, 9.5, 20.5)), (255, 0));
        let line = job(&square, Cover::Line(Stroke::new(4.0))).expect("it shows");
        assert_eq!((at(&line, 10.5, 20.5), at(&line, 20.5, 20.5)), (255, 0));
    }

    #[test]
    fn a_shadow_is_half_as_dark_at_the_edge_and_gone_far_out() {
        for blur in [4.0, 30.0] {
            let square = Path::rounded(Area::new(-60.0, 30.0, 220.0, 220.0), [0.0; 4]);
            let shadow = job(&square, Cover::Shadow(blur)).expect("it shows");
            let mask = shadow.draw();
            let pixels = mask.width as f32 / shadow.region.width;
            let dark = |x: f32, y: f32| {
                let place = |at: f32, start: f32| ((at - start) * pixels) as u32;
                let (column, row) = (place(x, shadow.region.x), place(y, shadow.region.y));
                mask.pixels[(row * mask.width + column) as usize]
            };
            // One pixel of a small mask is wide enough to matter at the edge.
            assert!(dark(50.0, 30.0).abs_diff(128) < 26, "{}", dark(50.0, 30.0));
            assert_eq!(dark(50.0, 90.0), 255);
            // The shape goes on past the window, so its shadow is just as dark there.
            assert_eq!(dark(0.5, 90.0), 255);
            assert!(dark(50.0, 30.0 - blur * 1.2) < 6);
        }
    }
}
