//! The printed part of the map. It is drawn tile by tile, so a brush only redoes the few tiles
//! it touches.

use kroma::{Area, Color, Image, Painter, Path, Point, Stroke, rgb};

use crate::contour::{BETWEEN_LINES, Cover, LINES_TO_STRONG, Lines, Part, above, lines};
use crate::ink::{
    COAST, CONTOUR, CONTOUR_DARK, INK, PAPER, ROAD, ROAD_EDGE, SEA, SHALLOW, SHELF, WOOD, WOOD_INK,
};
use crate::land::{COLUMNS, HEIGHT, Land, ROWS, STEP, Touched, WIDTH};
use crate::level::Scenery;
use crate::names::{Gap, HeightLabel};
use crate::route::distance;

/// Squares of the net along one side of a tile, and the metres that makes.
const SQUARES: usize = 20;
const TILE: f32 = SQUARES as f32 * STEP;
const TILES_ACROSS: usize = (COLUMNS - 1) / SQUARES;
const TILES_DOWN: usize = (ROWS - 1) / SQUARES;

/// The depths at which the sea gets a lighter blue, with that blue.
const DEPTHS: [(f32, Color); 3] = [(-14.0, SHELF), (-6.0, SHALLOW), (0.0, PAPER)];

struct Tile {
    /// What lies above each of the depths.
    covers: [Cover; DEPTHS.len()],
    lines: Lines,
}

pub struct Sheet {
    pub zoom: f32,
    tiles: Vec<Tile>,
    /// Darkens slopes that turn away from a light in the north-west, and lightens the others.
    shade: Image,
    streams: Vec<Path>,
    trees: Vec<Path>,
    heights: Vec<HeightLabel>,
    gaps: Vec<Gap>,
}

impl Sheet {
    pub fn new(land: &Land, scenery: &Scenery, zoom: f32) -> Self {
        let heights: Vec<HeightLabel> = scenery
            .ladders
            .iter()
            .flat_map(|(top, foot)| ladder(land, *top, *foot))
            .collect();
        let gaps: Vec<Gap> = scenery
            .names
            .iter()
            .map(|name| name.gap(zoom))
            .chain(heights.iter().map(|height| height.gap(zoom)))
            .collect();
        let tiles = (0..TILES_ACROSS * TILES_DOWN)
            .map(|index| tile(land, index, zoom, &gaps))
            .collect();
        Self {
            zoom,
            tiles,
            shade: shade(land),
            streams: streams(land, scenery, zoom),
            trees: trees(scenery, &gaps, zoom),
            heights,
            gaps,
        }
    }

    /// Draws again what a brush has changed.
    pub fn redo(&mut self, land: &Land, scenery: &Scenery, touched: Touched) {
        // A corner on the edge of a tile belongs to the one before it too.
        let span = |(first, last): (usize, usize), tiles: usize| {
            (first.saturating_sub(1) / SQUARES)..=(last / SQUARES).min(tiles - 1)
        };
        for row in span(touched.rows, TILES_DOWN) {
            for column in span(touched.columns, TILES_ACROSS) {
                let index = row * TILES_ACROSS + column;
                self.tiles[index] = tile(land, index, self.zoom, &self.gaps);
            }
        }
        self.shade = shade(land);
        self.streams = streams(land, scenery, self.zoom);
    }

    /// Draws the sheet with its top left corner at `origin`, as far as `view` shows it.
    pub fn draw(
        &self,
        paint: &mut Painter,
        land: &Land,
        scenery: &Scenery,
        origin: Point,
        view: Area,
    ) {
        let zoom = self.zoom;
        let at = |place: Point| Point::new(origin.x + place.x * zoom, origin.y + place.y * zoom);
        let shown: Vec<(Point, &Tile)> = self
            .tiles
            .iter()
            .enumerate()
            .map(|(index, tile)| (at(corner_of(index)), tile))
            .filter(|(corner, _)| {
                let side = TILE * zoom;
                corner.x + side >= view.x
                    && corner.y + side >= view.y
                    && corner.x <= view.right()
                    && corner.y <= view.bottom()
            })
            .collect();

        let sheet = Area::new(origin.x, origin.y, WIDTH * zoom, HEIGHT * zoom);
        paint.rect(sheet, SEA);
        for (depth, (_, color)) in DEPTHS.iter().enumerate() {
            for (corner, tile) in &shown {
                match &tile.covers[depth] {
                    Cover::None => {}
                    Cover::All => {
                        let side = TILE * zoom;
                        paint.rect(Area::new(corner.x, corner.y, side, side), *color);
                    }
                    Cover::Some(path) => {
                        paint.fill(&path.clone().moved(corner.x, corner.y), *color);
                    }
                }
            }
        }
        for wood in &scenery.woods {
            paint.fill(&closed_curve(wood, at), WOOD);
        }
        // The middle of each pixel of the shade lies on a corner of the net.
        let shade = Area::new(
            origin.x - STEP / 2.0 * zoom,
            origin.y - STEP / 2.0 * zoom,
            (WIDTH + STEP) * zoom,
            (HEIGHT + STEP) * zoom,
        );
        paint.image(shade, &self.shade, 0.0);
        draw_grid(paint, origin, zoom);
        for (corner, tile) in &shown {
            let mut stroke = |path: &Path, width: f32, color: Color| {
                paint.stroke(&path.clone().moved(corner.x, corner.y), width, color);
            };
            stroke(&tile.lines.thin, 0.7, CONTOUR);
            stroke(&tile.lines.strong, 1.3, CONTOUR_DARK);
        }
        for stream in &self.streams {
            paint.stroke(&stream.clone().moved(origin.x, origin.y), 1.3, COAST);
        }
        for (corner, tile) in &shown {
            let coast = tile.lines.coast.clone().moved(corner.x, corner.y);
            paint.stroke(&coast, 1.5, COAST);
        }
        for trees in &self.trees {
            paint.stroke(&trees.clone().moved(origin.x, origin.y), 0.9, WOOD_INK);
        }
        draw_ways(paint, scenery, at, zoom);
        for height in &self.heights {
            height.draw(paint, at(height.place));
        }
        paint.outline(sheet, 0.0, 1.0, INK);
        for name in &scenery.names {
            name.draw(paint, land, at(name.place));
        }
    }
}

fn corner_of(tile: usize) -> Point {
    let (row, column) = (tile / TILES_ACROSS, tile % TILES_ACROSS);
    Point::new(column as f32 * TILE, row as f32 * TILE)
}

fn tile(land: &Land, index: usize, zoom: f32, gaps: &[Gap]) -> Tile {
    let (row, column) = (index / TILES_ACROSS, index % TILES_ACROSS);
    let part = Part {
        columns: (column * SQUARES, (column + 1) * SQUARES),
        rows: (row * SQUARES, (row + 1) * SQUARES),
    };
    let corner = corner_of(index);
    let place = |point: Point| Point::new((point.x - corner.x) * zoom, (point.y - corner.y) * zoom);
    Tile {
        covers: DEPTHS.map(|(depth, _)| above(land, part, depth, place)),
        lines: lines(land, part, place, |point| {
            gaps.iter().any(|gap| gap.contains(point))
        }),
    }
}

/// Finds the places on a line down a slope where the strong lines cross it.
fn ladder(land: &Land, top: Point, foot: Point) -> Vec<HeightLabel> {
    let between = BETWEEN_LINES * LINES_TO_STRONG as f32;
    let length = distance(top, foot);
    let place = |along: f32| {
        let share = along / length;
        Point::new(
            top.x + (foot.x - top.x) * share,
            top.y + (foot.y - top.y) * share,
        )
    };
    let mut labels = Vec::new();
    for step in 0..length as usize {
        let (here, next) = (place(step as f32), place(step as f32 + 1.0));
        let (from, to) = (land.at(here), land.at(next));
        let number = (from.max(to) / between).floor();
        if number < 1.0 || from.min(to) >= number * between {
            continue;
        }
        let rise = land.rise(here);
        // Along the line is across the slope. Turned around if that would stand on its head.
        let mut turn = rise.x.atan2(-rise.y).to_degrees();
        if turn > 90.0 {
            turn -= 180.0;
        } else if turn < -90.0 {
            turn += 180.0;
        }
        labels.push(HeightLabel {
            place: here,
            height: (number * between) as i32,
            turn,
        });
    }
    labels
}

fn shade(land: &Land) -> Image {
    const DARK: Color = rgb(0x3f4a66);
    const LIGHT: Color = rgb(0xffffff);
    /// How strongly a slope of one metre for each metre is shaded.
    const STRENGTH: f32 = 0.30;
    const MOST: f32 = 0.30;
    let mut pixels = Vec::with_capacity(COLUMNS * ROWS * 4);
    for row in 0..ROWS {
        for column in 0..COLUMNS {
            let height = land.corner(column, row);
            let rise = land.rise(Point::new(column as f32 * STEP, row as f32 * STEP));
            // North-west is up and to the left, so ground that rises that way lies in shadow.
            let away = -(rise.x + rise.y) * STRENGTH;
            let color = if away > 0.0 { DARK } else { LIGHT };
            let fade = (height / 2.0).clamp(0.0, 1.0);
            let opacity = away.abs().min(MOST) * fade;
            let bytes = [color.red, color.green, color.blue, opacity];
            pixels.extend(bytes.map(|share| (share * 255.0).round() as u8));
        }
    }
    // The size is the one that was just filled.
    Image::from_rgba(COLUMNS as u32, ROWS as u32, pixels).expect("a pixel for each corner")
}

fn streams(land: &Land, scenery: &Scenery, zoom: f32) -> Vec<Path> {
    let springs = scenery
        .springs
        .iter()
        .filter(|spring| land.at(**spring) > 0.0);
    springs
        .map(|spring| {
            let course = land.stream(*spring);
            // Every third point is enough for a curve.
            let points: Vec<Point> = course
                .iter()
                .step_by(3)
                .chain(course.last())
                .map(|place| Point::new(place.x * zoom, place.y * zoom))
                .collect();
            Path::smooth(&points)
        })
        .collect()
}

/// Small firs and round trees, a little out of line, for every wood.
fn trees(scenery: &Scenery, gaps: &[Gap], zoom: f32) -> Vec<Path> {
    const APART: f32 = 15.0;
    /// Trees keep this far from roads and from the edge, in metres.
    const CLEAR: f32 = 7.0;
    let ways: Vec<&[Point]> = scenery
        .roads
        .iter()
        .chain(&scenery.tracks)
        .map(Vec::as_slice)
        .collect();
    let size = zoom.clamp(0.75, 1.6);
    let mut chance = Chance(9);
    let mut woods = Vec::new();
    for wood in &scenery.woods {
        let outline = closed_curve(wood, |place| place);
        let bounds = outline.bounds();
        let mut path = Path::new();
        let mut row = 0;
        while (row as f32) * APART * 0.8 < bounds.height {
            let shift = if row % 2 == 0 { 0.0 } else { APART / 2.0 };
            let mut x = bounds.x + shift;
            while x < bounds.right() {
                let tree = Point::new(
                    x + chance.next(5.0),
                    bounds.y + row as f32 * APART * 0.8 + chance.next(4.0),
                );
                let is_fir = chance.next(1.0) > -0.35;
                x += APART;
                let around = [(CLEAR, 0.0), (-CLEAR, 0.0), (0.0, CLEAR), (0.0, -CLEAR)];
                let is_inside = around
                    .iter()
                    .all(|(x, y)| outline.contains(Point::new(tree.x + x, tree.y + y)));
                let is_free = !gaps.iter().any(|gap| gap.contains(tree))
                    && !ways.iter().any(|way| is_near(way, tree, CLEAR));
                if is_inside && is_free {
                    let foot = Point::new(tree.x * zoom, tree.y * zoom);
                    path = path.and(&if is_fir {
                        fir(foot, size)
                    } else {
                        broadleaf(foot, size)
                    });
                }
            }
            row += 1;
        }
        woods.push(path);
    }
    woods
}

/// Numbers that look thrown but are the same every time.
struct Chance(u32);

impl Chance {
    /// A number between `-most` and `most`.
    fn next(&mut self, most: f32) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((self.0 >> 16) as f32 / 32_768.0 - 1.0) * most
    }
}

fn fir(middle: Point, size: f32) -> Path {
    let at = |x: f32, y: f32| Point::new(middle.x + x * size, middle.y + y * size);
    Path::polygon(&[at(0.0, -4.4), at(2.4, 1.6), at(-2.4, 1.6)])
        .move_to(at(0.0, 1.6))
        .line_to(at(0.0, 3.6))
}

fn broadleaf(middle: Point, size: f32) -> Path {
    let at = |x: f32, y: f32| Point::new(middle.x + x * size, middle.y + y * size);
    Path::circle(at(0.0, -1.2), 2.5 * size)
        .move_to(at(0.0, 1.3))
        .line_to(at(0.0, 3.6))
}

fn is_near(way: &[Point], place: Point, reach: f32) -> bool {
    way.windows(2).any(|leg| {
        let (from, to) = (leg[0], leg[1]);
        let length = distance(from, to).max(f32::EPSILON);
        let along = ((place.x - from.x) * (to.x - from.x) + (place.y - from.y) * (to.y - from.y))
            / (length * length);
        let share = along.clamp(0.0, 1.0);
        let nearest = Point::new(
            from.x + (to.x - from.x) * share,
            from.y + (to.y - from.y) * share,
        );
        distance(nearest, place) < reach
    })
}

/// A smooth outline through points, back to the first one.
fn closed_curve(points: &[Point], at: impl Fn(Point) -> Point) -> Path {
    let count = points.len();
    let around = |index: usize| at(points[index % count]);
    let middle = |from: Point, to: Point| Point::new((from.x + to.x) / 2.0, (from.y + to.y) / 2.0);
    let mut path = Path::new().move_to(middle(around(0), around(1)));
    for index in 1..=count {
        path = path.bend_to(around(index), middle(around(index), around(index + 1)));
    }
    path.close()
}

/// Metres between two lines of the grid.
pub const GRID: f32 = 100.0;

fn draw_grid(paint: &mut Painter, origin: Point, zoom: f32) {
    let color = COAST.alpha(0.26);
    let line = paint.pixel().max(0.5);
    for number in 1..(WIDTH / GRID) as usize {
        let x = origin.x + number as f32 * GRID * zoom;
        paint.rect(Area::new(x, origin.y, line, HEIGHT * zoom), color);
    }
    for number in 1..(HEIGHT / GRID) as usize {
        let y = origin.y + number as f32 * GRID * zoom;
        paint.rect(Area::new(origin.x, y, WIDTH * zoom, line), color);
    }
}

/// Roads, tracks, houses and piers.
fn draw_ways(paint: &mut Painter, scenery: &Scenery, at: impl Fn(Point) -> Point, zoom: f32) {
    let size = zoom.sqrt();
    let curve = |way: &Vec<Point>| {
        let points: Vec<Point> = way.iter().map(|place| at(*place)).collect();
        Path::smooth(&points)
    };
    for track in &scenery.tracks {
        paint.stroke(
            &curve(track),
            Stroke::new(1.4 * size).dashed(5.0, 2.6),
            ROAD_EDGE,
        );
    }
    for road in &scenery.roads {
        paint.stroke(&curve(road), 5.0 * size, ROAD_EDGE);
    }
    for road in &scenery.roads {
        paint.stroke(&curve(road), 3.2 * size, ROAD);
    }
    for pier in &scenery.piers {
        paint.stroke(&curve(pier), 3.0 * size, INK);
    }
    for house in &scenery.houses {
        let middle = at(house.middle);
        let (width, depth) = (house.width * zoom, house.depth * zoom);
        let walls = Area::new(middle.x - width / 2.0, middle.y - depth / 2.0, width, depth);
        paint.turned(house.turn, middle, |paint| paint.rect(walls, INK));
    }
}
