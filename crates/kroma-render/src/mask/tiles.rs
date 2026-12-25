//! Covers a large shape square by square, so one that changes in one corner is redrawn only there.

use std::hash::{DefaultHasher, Hash, Hasher};

use kroma_core::geometry::Point;
use kroma_core::path::Outline;

use super::inside;
use super::pieces::{Look, Piece, SIDE, join};

/// A part of a mask, with all it takes to draw it.
pub(crate) struct Tile {
    pub piece: Piece,
    pub ink: Option<Ink>,
}

/// What covers a tile that has an edge in it.
pub(crate) struct Ink {
    /// Two tiles with the same key look the same.
    pub key: u64,
    /// How often the path runs around the left end of each row.
    turns: Vec<f32>,
    /// The parts of the edge inside the tile, from its top left corner.
    lines: Vec<[Point; 2]>,
    even_odd: bool,
    size: (usize, usize),
}

impl Ink {
    pub fn draw(&self) -> Vec<u8> {
        let (width, height) = self.size;
        let lines = self.lines.iter().map(|[from, to]| (*from, *to));
        inside::cover_lines(lines, &self.turns, self.even_odd, width, height)
    }
}

/**
    Places on the edge are kept to this part of a pixel. All sums of such steps are exact, so a
    square far from a change gets the same key again.
*/
const STEPS_PER_PIXEL: f32 = 256.0;
const LONG: f32 = SIDE as f32;

/// The squares in which something shows. Full ones next to each other become one.
pub(super) fn tiles(outline: &Outline, even_odd: bool, width: usize, height: usize) -> Vec<Tile> {
    let side = SIDE as usize;
    let (columns, bands) = (width.div_ceil(side), height.div_ceil(side));
    let mut sorted = Sorted {
        columns,
        before: vec![0.0; bands * side],
        lines: vec![Vec::new(); columns * bands],
    };
    for (from, to) in outline.closed_lines() {
        sorted.add(from, to, height as f32);
    }

    let mut tiles: Vec<Tile> = Vec::new();
    let mut lines = sorted.lines.into_iter();
    for (band, turns) in sorted.before.chunks_exact_mut(side).enumerate() {
        let top = band * side;
        let tall = side.min(height - top);
        for column in 0..columns {
            let left = column * side;
            let mut inner = lines.next().unwrap_or_default();
            let piece = |look| Piece {
                left: left as u32,
                top: top as u32,
                width: side.min(width - left) as u32,
                height: tall as u32,
                look,
            };
            let rows = &mut turns[..tall];
            let is_even = inner.is_empty() && rows.iter().all(|turn| *turn == rows[0]);
            if !is_even {
                inner.sort_unstable_by_key(|[from, to]| bits(*from, *to));
                let look = piece(Look::Mixed);
                let size = (look.width as usize, tall);
                tiles.push(Tile {
                    ink: Some(ink(rows, &inner, even_odd, size)),
                    piece: look,
                });
            } else if inside::share(rows[0], even_odd) > 0.0 {
                let full = piece(Look::Full);
                let is_joined = tiles
                    .last_mut()
                    .is_some_and(|last| join(&mut last.piece, &full));
                if !is_joined {
                    tiles.push(Tile {
                        piece: full,
                        ink: None,
                    });
                }
            }
            for [from, to] in inner {
                add_turns(rows, from.y, to.y);
            }
        }
    }
    tiles
}

fn ink(turns: &[f32], lines: &[[Point; 2]], even_odd: bool, size: (usize, usize)) -> Ink {
    let mut hasher = DefaultHasher::new();
    (size, even_odd).hash(&mut hasher);
    for turn in turns {
        turn.to_bits().hash(&mut hasher);
    }
    for [from, to] in lines {
        bits(*from, *to).hash(&mut hasher);
    }
    Ink {
        key: hasher.finish(),
        turns: turns.to_vec(),
        lines: lines.to_vec(),
        even_odd,
        size,
    }
}

fn bits(from: Point, to: Point) -> [u32; 4] {
    [from.x, from.y, to.x, to.y].map(f32::to_bits)
}

/// All lines of an edge, cut up into the squares they run through.
struct Sorted {
    columns: usize,
    /// For each row, how often the path runs around its left end.
    before: Vec<f32>,
    lines: Vec<Vec<[Point; 2]>>,
}

impl Sorted {
    fn add(&mut self, from: Point, to: Point, bottom: f32) {
        // A level line adds nothing: the lines at both of its ends say what is inside.
        let (top, low) = (from.y.min(to.y).max(0.0), from.y.max(to.y).min(bottom));
        if top >= low {
            return;
        }
        let slope = (to.x - from.x) / (to.y - from.y);
        let at_height = |y: f32| Point::new(from.x + (y - from.y) * slope, y);
        let bands = (top / LONG) as usize..(low / LONG).ceil() as usize;
        for band in bands {
            let start = band as f32 * LONG;
            let (high, end) = (at_height(top.max(start)), at_height(low.min(start + LONG)));
            let (one, other) = if from.y < to.y {
                (high, end)
            } else {
                (end, high)
            };
            self.add_in_band(band, one, other);
        }
    }

    /// Adds a line that lies in one band of squares.
    fn add_in_band(&mut self, band: usize, from: Point, to: Point) {
        let start = band as f32 * LONG;
        let run = to.x - from.x;
        // Every side of a square on the way, and both ends.
        let across = |x: f32| {
            let share = if run == 0.0 { 0.0 } else { (x - from.x) / run };
            Point::new(x, from.y + (to.y - from.y) * share)
        };
        let (low, high) = (from.x.min(to.x), from.x.max(to.x));
        let first = (low / LONG).floor().max(-1.0) as i32 + 1;
        let last = ((high / LONG).ceil() as i32 - 1).min(self.columns as i32);
        let mut stops = Vec::with_capacity(4);
        stops.push(from);
        stops.extend((first..=last).map(|side| across(side as f32 * LONG)));
        if run < 0.0 {
            stops[1..].reverse();
        }
        stops.push(to);
        for pair in stops.windows(2) {
            let (from, to) = (rounded(pair[0]), rounded(pair[1]));
            if from.y == to.y {
                continue;
            }
            let middle = (pair[0].x + pair[1].x) / 2.0;
            if middle < 0.0 {
                let rows = band * SIDE as usize;
                let rows = &mut self.before[rows..rows + SIDE as usize];
                add_turns(rows, from.y - start, to.y - start);
            } else if middle < self.columns as f32 * LONG {
                let column = (middle / LONG) as usize;
                let left = column as f32 * LONG;
                let inside =
                    |point: Point| Point::new((point.x - left).clamp(0.0, LONG), point.y - start);
                self.lines[band * self.columns + column].push([inside(from), inside(to)]);
            }
        }
    }
}

fn rounded(point: Point) -> Point {
    let round = |value: f32| (value * STEPS_PER_PIXEL).round() / STEPS_PER_PIXEL;
    Point::new(round(point.x), round(point.y))
}

/// Notes in every row that a line passed by, on its way down or up.
fn add_turns(rows: &mut [f32], from: f32, to: f32) {
    let (direction, top, bottom) = if from < to {
        (1.0, from, to)
    } else {
        (-1.0, to, from)
    };
    let last = (bottom.ceil() as usize).min(rows.len());
    for (row, turns) in rows.iter_mut().enumerate().take(last).skip(top as usize) {
        let (high, low) = (top.max(row as f32), bottom.min(row as f32 + 1.0));
        *turns += (low - high) * direction;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kroma_core::geometry::Area;
    use kroma_core::path::Path;

    /// Puts all tiles back into one mask.
    fn whole(path: &Path, width: usize, height: usize) -> Vec<u8> {
        let mut pixels = vec![0; width * height];
        for Tile { piece, ink } in tiles(&path.outline(1.0), path.is_even_odd(), width, height) {
            let wide = piece.width as usize;
            let inner = ink.map_or(vec![255; wide * piece.height as usize], |ink| ink.draw());
            for (row, from) in inner.chunks_exact(wide).enumerate() {
                let start = (piece.top as usize + row) * width + piece.left as usize;
                pixels[start..start + wide].copy_from_slice(from);
            }
        }
        pixels
    }

    fn check(path: &Path, name: &str) {
        const SIZE: (usize, usize) = (300, 210);
        let expected = inside::cover(&path.outline(1.0), path.is_even_odd(), SIZE.0, SIZE.1);
        let found = whole(path, SIZE.0, SIZE.1);
        let most = expected
            .iter()
            .zip(&found)
            .map(|(one, other)| one.abs_diff(*other))
            .max();
        assert!(most.unwrap_or(0) <= 2, "{name} is off by {most:?}");
    }

    #[test]
    fn tiles_together_are_the_same_as_the_whole() {
        let panel = Path::rounded(Area::new(1.3, 2.7, 290.0, 200.0), [26.0; 4]);
        let hole = Path::circle((128.0, 64.0), 40.0);
        check(&panel, "panel");
        check(&panel.clone().and(&hole).even_odd(), "panel with a hole");
        check(
            &panel.hole(&hole),
            "panel with a hole that runs the other way",
        );
        check(&Path::circle((150.0, 100.0), 400.0), "circle all around");
        check(
            &Path::circle((-20.0, 100.0), 150.0),
            "circle that sticks out on the left",
        );
        check(
            &Path::circle((310.0, 215.0), 150.0),
            "circle that sticks out on the right",
        );
        let on_the_sides = Path::rounded(Area::new(64.0, 64.0, 128.0, 64.0), [0.0; 4]);
        check(&on_the_sides, "square along the tiles");
        let between = Path::rounded(Area::new(64.4, 64.5, 128.2, 64.3), [0.0; 4]);
        check(&between, "square between the pixels");
        let flat = [
            (0.0, 10.0),
            (299.0, 11.0),
            (150.0, 200.0),
            (2.0, 60.0),
            (290.0, 40.0),
        ];
        let star: Vec<Point> = flat.into_iter().map(Point::from).collect();
        check(&Path::polygon(&star), "star");
        check(&Path::polygon(&star).even_odd(), "star with holes");
    }

    #[test]
    fn a_change_in_one_corner_leaves_the_other_tiles() {
        let panel = Path::rounded(Area::new(1.0, 1.0, 600.0, 500.0), [26.0; 4]);
        let keys = |button: Point| -> Vec<u64> {
            let path = panel.cut(&Path::circle(button, 30.0), 10.0, 16.0);
            let tiles = tiles(&path.outline(1.0), path.is_even_odd(), 602, 502);
            tiles
                .iter()
                .filter_map(|tile| tile.ink.as_ref())
                .map(|ink| ink.key)
                .collect()
        };
        let (before, after) = (keys((590.0, 250.0).into()), keys((588.0, 253.0).into()));
        let new = after.iter().filter(|key| !before.contains(key)).count();
        assert!(after.len() > 25, "only {} tiles have an edge", after.len());
        assert!((1..=9).contains(&new), "{new} tiles changed");
    }
}
