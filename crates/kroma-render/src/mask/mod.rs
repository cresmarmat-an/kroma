//! Turns paths into masks: pictures that only say how much of each pixel is covered.

mod inside;
mod line;
mod pieces;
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

/// A path at its size on the screen, cut down to the part that shows.
pub(crate) struct Job {
    /// The pixels it covers. Always whole ones.
    pub region: Area,
    /// Two jobs with the same key give the same mask.
    pub key: u64,
    path: Path,
    stroke: Option<Stroke>,
    /// Mask pixels in one screen pixel. 1 except for huge paths.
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
        Plans the mask of a path. `place` takes its points to pixels, `scale` does the same for the
        width of its line, and `visible` is what the window shows. Nothing comes back when nothing
        of the path shows.
    */
    pub fn new(
        path: &Path,
        stroke: Option<Stroke>,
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
        let stroke = stroke.map(|stroke| Stroke {
            width: stroke.width * scale,
            dashes: stroke
                .dashes
                .map(|(dash, space)| (dash * scale, space * scale)),
            ..stroke
        });
        let reach = MARGIN + stroke.map_or(0.0, |stroke| line_reach(&stroke));
        let covered = whole_pixels(path.reach().grow(reach).intersect(visible));
        if covered.width <= 0.0 || covered.height <= 0.0 {
            return None;
        }
        let detail = (LARGEST_SIDE / covered.width.max(covered.height)).min(1.0);
        let path = path.map(|point| {
            let along = |value: f32| (value * detail * STEPS_PER_PIXEL).round() / STEPS_PER_PIXEL;
            Point::new(along(point.x - covered.x), along(point.y - covered.y))
        });
        let stroke = stroke.map(|stroke| Stroke {
            width: stroke.width * detail,
            dashes: stroke
                .dashes
                .map(|(dash, space)| (dash * detail, space * detail)),
            ..stroke
        });
        let mut job = Self {
            region: covered,
            key: 0,
            path,
            stroke,
            detail,
        };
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
        (self.stroke.is_none() && is_large).then(|| {
            let outline = self.path.outline(1.0);
            tiles::tiles(&outline, self.path.is_even_odd(), width, height)
        })
    }

    /// Draws the mask.
    pub fn draw(&self) -> Mask {
        let (width, height) = self.size();
        let outline = self.path.outline(1.0);
        let pixels = match &self.stroke {
            Some(stroke) => line::cover(&outline, stroke, width, height),
            None => inside::cover(&outline, self.path.is_even_odd(), width, height),
        };
        Mask {
            width: width as u32,
            height: height as u32,
            pixels,
        }
    }

    fn size(&self) -> (usize, usize) {
        let pixels = |length: f32| (length * self.detail).ceil().max(1.0) as usize;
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
        if let Some(stroke) = &self.stroke {
            stroke.width.to_bits().hash(&mut hasher);
            (stroke.ends, stroke.corners).hash(&mut hasher);
            let dashes = stroke
                .dashes
                .map(|(dash, space)| [dash, space].map(f32::to_bits));
            dashes.hash(&mut hasher);
        }
        hasher.finish()
    }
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

    fn job(path: &Path, stroke: Option<Stroke>) -> Option<Job> {
        Job::new(path, stroke, 1.0, WINDOW, |point| point)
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
        let first = job(&circle, None).expect("it shows");
        let moved = job(&circle.clone().moved(5.0, 30.0), None).expect("it shows");
        assert_eq!(first.key, moved.key);
        assert_ne!(first.region, moved.region);
        let other = job(&circle.moved(0.5, 0.0), None).expect("it shows");
        assert_ne!(first.key, other.key);
    }

    #[test]
    fn only_what_shows_is_drawn() {
        let huge = Path::circle((50.0, 50.0), 1e6);
        let job = job(&huge, None).expect("it shows");
        assert_eq!(job.region, WINDOW);
        assert!(job.draw().pixels.iter().all(|&covered| covered == 255));
    }

    #[test]
    fn nothing_shows_outside_the_window_or_without_numbers() {
        assert!(job(&Path::circle((-50.0, 0.0), 10.0), None).is_none());
        assert!(job(&Path::circle((f32::NAN, 0.0), 10.0), None).is_none());
        assert!(job(&Path::new(), None).is_none());
    }

    #[test]
    fn shapes_and_lines_cover_what_they_should() {
        let square = Path::rounded(Area::new(10.0, 10.0, 20.0, 20.0), [0.0; 4]);
        let filled = job(&square, None).expect("it shows");
        assert_eq!((at(&filled, 10.5, 10.5), at(&filled, 9.5, 20.5)), (255, 0));
        let line = job(&square, Some(Stroke::new(4.0))).expect("it shows");
        assert_eq!((at(&line, 10.5, 20.5), at(&line, 20.5, 20.5)), (255, 0));
    }
}
