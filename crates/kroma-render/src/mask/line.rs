//! Covers a line along a path.

use kroma_core::geometry::Point;
use kroma_core::path::{Corners, Ends, Outline, Part, Stroke};

use super::byte;

/// How far a sharp corner may stick out, in half widths. Narrower corners are rounded.
pub(super) const LONGEST_POINT: f32 = 4.0;
/// Shorter patterns than this many pixels look like a solid line, and are drawn as one.
const SHORTEST_PATTERN: f32 = 0.5;

/// How much of each pixel lies under the line.
pub(super) fn cover(outline: &Outline, stroke: &Stroke, width: usize, height: usize) -> Vec<u8> {
    // Thinner than a pixel, a line gets fainter and not narrower. It would fall apart otherwise.
    let strength = stroke.width.clamp(0.0, 1.0);
    let mut canvas = Canvas {
        pixels: vec![0; width * height],
        width,
        height,
        half: stroke.width.max(1.0) / 2.0,
        strength,
    };
    let pattern = stroke
        .dashes
        .filter(|(dash, space)| *dash >= 0.0 && *space > 0.0 && dash + space > SHORTEST_PATTERN);
    for part in outline.parts() {
        match pattern {
            Some((dash, space)) => {
                for piece in split(part, dash, space) {
                    canvas.draw(&piece, stroke);
                }
            }
            None => canvas.draw(part, stroke),
        }
    }
    canvas.pixels
}

/// Cuts a part into dashes.
fn split(part: &Part, dash: f32, space: f32) -> Vec<Part> {
    let mut pieces = Vec::new();
    let mut piece = Part::default();
    let mut drawing = true;
    let mut left = dash;
    let count = part.points.len();
    let lines = if part.closed {
        count
    } else {
        count.saturating_sub(1)
    };
    let put = |piece: &mut Part, point: Point, corner: bool| {
        if piece.points.last() != Some(&point) {
            piece.points.push(point);
            piece.corners.push(corner);
        }
    };
    if let Some(first) = part.points.first() {
        put(&mut piece, *first, true);
    }
    for index in 0..lines {
        let next = (index + 1) % count;
        let (from, to) = (part.points[index], part.points[next]);
        let length = (to.x - from.x).hypot(to.y - from.y);
        let mut done = 0.0;
        while length - done > left {
            done += left;
            let share = done / length;
            let cut = Point::new(
                from.x + (to.x - from.x) * share,
                from.y + (to.y - from.y) * share,
            );
            if drawing {
                put(&mut piece, cut, true);
                pieces.push(std::mem::take(&mut piece));
            } else {
                put(&mut piece, cut, true);
            }
            drawing = !drawing;
            left = if drawing { dash } else { space };
        }
        left -= length - done;
        if drawing {
            put(&mut piece, to, part.corners[next]);
        }
    }
    if drawing {
        pieces.push(piece);
    }
    pieces
}

struct Canvas {
    pixels: Vec<u8>,
    width: usize,
    height: usize,
    /// Half the width of the line.
    half: f32,
    strength: f32,
}

/// One straight piece of the line, with its direction.
#[derive(Clone, Copy)]
struct Segment {
    start: Point,
    along: Point,
    length: f32,
}

impl Segment {
    fn new(start: Point, end: Point) -> Self {
        let (x, y) = (end.x - start.x, end.y - start.y);
        let length = x.hypot(y);
        // Points are never on top of each other, but a dot is drawn as a line of no length.
        let along = if length > 0.0 {
            Point::new(x / length, y / length)
        } else {
            Point::new(1.0, 0.0)
        };
        Self {
            start,
            along,
            length,
        }
    }

    fn end(&self) -> Point {
        Point::new(
            self.start.x + self.along.x * self.length,
            self.start.y + self.along.y * self.length,
        )
    }

    /// How far along the segment a point is, and how far beside it.
    fn measure(&self, point: Point) -> (f32, f32) {
        let (x, y) = (point.x - self.start.x, point.y - self.start.y);
        (
            x * self.along.x + y * self.along.y,
            y * self.along.x - x * self.along.y,
        )
    }
}

impl Canvas {
    fn draw(&mut self, part: &Part, stroke: &Stroke) {
        let count = part.points.len();
        if let [dot] = part.points[..] {
            // A dash of no length is a dot when its ends are round, and nothing when they aren't.
            if stroke.ends == Ends::Round {
                self.segment(Segment::new(dot, dot), [true; 2]);
            }
            return;
        }
        let segments: Vec<Segment> = (0..if part.closed { count } else { count.max(1) - 1 })
            .map(|index| Segment::new(part.points[index], part.points[(index + 1) % count]))
            .collect();
        // Whether the point at an index is round, or cut off so something else can finish it.
        let is_round = |index: usize| {
            let at_an_end = !part.closed && (index == 0 || index == count - 1);
            if at_an_end {
                return stroke.ends == Ends::Round;
            }
            let before = &segments[(index + segments.len() - 1) % segments.len()];
            let sharp = stroke.corners == Corners::Sharp && part.corners[index];
            !sharp || !has_short_point(before, &segments[index % segments.len()])
        };
        for (index, segment) in segments.iter().enumerate() {
            self.segment(*segment, [is_round(index), is_round((index + 1) % count)]);
        }
        for index in 0..count {
            let inner = part.closed || (index > 0 && index < count - 1);
            if inner && !is_round(index) {
                let before = segments[(index + segments.len() - 1) % segments.len()];
                self.corner(before, segments[index]);
            }
        }
    }

    fn segment(&mut self, segment: Segment, round: [bool; 2]) {
        let half = self.half;
        self.paint(segment, half + 1.0, |point| {
            let (along, beside) = segment.measure(point);
            let past = along - segment.length;
            if along < 0.0 && round[0] {
                along.hypot(beside) - half
            } else if past > 0.0 && round[1] {
                past.hypot(beside) - half
            } else {
                // A round end needs no cutting off, so only the flat ones count here.
                let before = if round[0] { f32::NEG_INFINITY } else { -along };
                let after = if round[1] { f32::NEG_INFINITY } else { past };
                (beside.abs() - half).max(before).max(after)
            }
        });
    }

    /// The point where two segments meet: what is beside both of them and past both ends.
    fn corner(&mut self, before: Segment, after: Segment) {
        let half = self.half;
        let dot = Segment::new(after.start, after.start);
        self.paint(dot, half * LONGEST_POINT + 1.0, |point| {
            let (along_before, beside_before) = before.measure(point);
            let (along_after, beside_after) = after.measure(point);
            // It lies one pixel over both segments, or the seam between them would show.
            let past_before = before.length - along_before - 1.0;
            let past_after = along_after - 1.0;
            (beside_before.abs() - half)
                .max(beside_after.abs() - half)
                .max(past_before)
                .max(past_after)
        });
    }

    /// Fills the pixels around a segment, given how far each one is from the edge of the ink.
    fn paint(&mut self, segment: Segment, reach: f32, distance: impl Fn(Point) -> f32) {
        let (start, end) = (segment.start, segment.end());
        let first = (start.y.min(end.y) - reach).floor().max(0.0) as usize;
        let last = (start.y.max(end.y) + reach)
            .ceil()
            .clamp(0.0, self.height as f32) as usize;
        for row in first..last {
            let y = row as f32 + 0.5;
            let Some((left, right)) = span(start, end, y, reach) else {
                continue;
            };
            let from = left.floor().max(0.0) as usize;
            let to = right.ceil().clamp(0.0, self.width as f32) as usize;
            for column in from..to {
                let away = distance(Point::new(column as f32 + 0.5, y));
                let covered = byte((0.5 - away).clamp(0.0, 1.0) * self.strength);
                let pixel = &mut self.pixels[row * self.width + column];
                *pixel = (*pixel).max(covered);
            }
        }
    }
}

/// The part of a row that is within reach of a segment.
fn span(start: Point, end: Point, y: f32, reach: f32) -> Option<(f32, f32)> {
    let (dx, dy) = (end.x - start.x, end.y - start.y);
    let (mut from, mut to) = (0.0_f32, 1.0_f32);
    if dy != 0.0 {
        let (a, b) = ((y - reach - start.y) / dy, (y + reach - start.y) / dy);
        (from, to) = (from.max(a.min(b)), to.min(a.max(b)));
    }
    let (a, b) = (start.x + dx * from, start.x + dx * to);
    (from <= to).then(|| (a.min(b) - reach, a.max(b) + reach))
}

/// Whether the outside of a corner ends close enough by to be drawn as a point.
fn has_short_point(before: &Segment, after: &Segment) -> bool {
    let same_way = before.along.x * after.along.x + before.along.y * after.along.y;
    // The point is one half width over the cosine of half the turn.
    let half_turn = ((1.0 + same_way) / 2.0).max(0.0).sqrt();
    half_turn * LONGEST_POINT > 1.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use kroma_core::path::Path;

    const SIDE: usize = 20;

    fn covered(path: &Path, stroke: Stroke) -> impl Fn(usize, usize) -> u8 + use<> {
        let pixels = cover(&path.outline(1.0), &stroke, SIDE, SIDE);
        move |column, row| pixels[row * SIDE + column]
    }

    fn across() -> Path {
        Path::new().move_to((5.0, 10.0)).line_to((15.0, 10.0))
    }

    #[test]
    fn ends_are_round_or_flat() {
        let round = covered(&across(), Stroke::new(6.0));
        let flat = covered(&across(), Stroke::new(6.0).flat());
        assert_eq!((round(10, 7), flat(10, 7), flat(10, 6)), (255, 255, 0));
        assert_eq!((round(3, 10), flat(4, 10)), (255, 0));
        assert_eq!(round(2, 7), 0, "the corner past a round end");
    }

    #[test]
    fn corners_are_round_or_sharp() {
        let corner = Path::new()
            .move_to((16.0, 5.0))
            .line_to((5.0, 5.0))
            .line_to((5.0, 16.0));
        let round = covered(&corner, Stroke::new(6.0));
        let sharp = covered(&corner, Stroke::new(6.0).sharp());
        assert_eq!((round(2, 2), sharp(2, 2)), (0, 255));
        // Where the two lines meet there is no seam.
        for place in [(5, 5), (4, 4), (5, 3), (3, 5), (6, 6)] {
            assert_eq!(sharp(place.0, place.1), 255, "{place:?}");
        }
    }

    #[test]
    fn the_narrowest_corners_are_never_endless() {
        let spike = Path::new()
            .move_to((2.0, 9.8))
            .line_to((10.0, 10.0))
            .line_to((2.0, 10.2));
        let sharp = covered(&spike, Stroke::new(4.0).sharp());
        assert_eq!(sharp(14, 10), 0);
    }

    #[test]
    fn dashes_leave_gaps() {
        let dashed = covered(&across(), Stroke::new(2.0).flat().dashed(2.0, 2.0));
        let row: Vec<bool> = (5..15).map(|column| dashed(column, 10) == 255).collect();
        let (yes, no) = (true, false);
        assert_eq!(row, [yes, yes, no, no, yes, yes, no, no, yes, yes]);
    }

    #[test]
    fn dashes_of_no_length_are_dots() {
        let dotted = Stroke::new(2.0).dashed(0.0, 5.0);
        let round = covered(&across(), dotted);
        assert!(round(5, 10) > 200 && round(10, 10) > 200 && round(7, 10) == 0);
        assert_eq!(covered(&across(), dotted.flat())(5, 10), 0);
    }

    #[test]
    fn hairlines_get_faint_instead_of_broken() {
        let level = Path::new().move_to((2.0, 10.5)).line_to((18.0, 10.5));
        let thin = covered(&level, Stroke::new(0.5));
        assert_eq!((thin(10, 10), thin(10, 9)), (128, 0));
    }
}
