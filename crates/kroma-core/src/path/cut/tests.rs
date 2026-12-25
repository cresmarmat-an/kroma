use super::*;

const GAP: f32 = 12.0;
const LIP: f32 = 18.0;
const RADIUS: f32 = 44.0;

fn panel() -> Path {
    Path::rounded(Area::new(100.0, 100.0, 300.0, 200.0), [26.0; 4])
}

fn button(x: f32, y: f32) -> Path {
    Path::circle((x, y), RADIUS)
}

fn points(path: &Path) -> Vec<Point> {
    let outline = path.outline(1.0);
    let parts = outline.parts().iter();
    parts.flat_map(|part| part.points.clone()).collect()
}

/// How far a point is from the lines of a path.
fn distance(path: &Path, point: Point) -> f32 {
    let everywhere = path.reach().grow(1000.0);
    Edge::new(path, everywhere).distance(point).abs()
}

fn from_button(point: Point, x: f32, y: f32) -> f32 {
    (point.x - x).hypot(point.y - y)
}

/// The sharpest turn of an edge, in degrees, over a way of a few pixels.
fn sharpest_turn(path: &Path) -> f32 {
    const WAY: f32 = 3.0;
    let mut sharpest: f32 = 0.0;
    for part in path.outline(1.0).parts() {
        let count = part.points.len();
        let direction_after = |start: usize, step: usize| {
            let from = part.points[start];
            let far = (1..count)
                .map(|ahead| part.points[(start + ahead * step) % count])
                .find(|to| from_button(*to, from.x, from.y) >= WAY)?;
            Some((far.y - from.y).atan2(far.x - from.x).to_degrees())
        };
        for start in 0..count {
            let ways = direction_after(start, 1).zip(direction_after(start, count - 1));
            if let Some((ahead, back)) = ways {
                let turn = (ahead - back).rem_euclid(360.0) - 180.0;
                sharpest = sharpest.max(turn.abs());
            }
        }
    }
    sharpest
}

#[test]
fn a_shape_inside_leaves_a_hole_with_an_even_gap() {
    let cut = panel().cut(&button(250.0, 200.0), GAP, LIP);
    assert_eq!(cut.outline(1.0).parts().len(), 2);
    let hole = points(&cut)
        .into_iter()
        .filter(|point| from_button(*point, 250.0, 200.0) < 70.0);
    let mut count = 0;
    for point in hole {
        let gap = from_button(point, 250.0, 200.0) - RADIUS;
        assert!((gap - GAP).abs() < 0.05, "{gap}");
        count += 1;
    }
    assert!(count > 100);
}

#[test]
fn a_shape_far_away_changes_nothing() {
    let panel = panel();
    assert_eq!(panel.cut(&button(500.0, 200.0), GAP, LIP), panel);
    assert_eq!(panel.cut(&Path::new(), GAP, LIP), panel);
    assert_eq!(panel.cut(&button(f32::NAN, 200.0), GAP, LIP), panel);
    assert_eq!(panel.cut(&button(250.0, 200.0), f32::INFINITY, LIP), panel);
}

#[test]
fn a_shape_over_everything_leaves_nothing() {
    let small = Path::rounded(Area::new(220.0, 180.0, 40.0, 30.0), [8.0; 4]);
    assert!(small.cut(&button(240.0, 195.0), GAP, LIP).is_empty());
}

#[test]
fn the_edge_never_comes_closer_than_the_gap_and_has_no_spikes() {
    let panel = panel();
    // Along the top edge, over a corner, down the left side and slowly out of the middle.
    let places = (0..130).map(|step| {
        let way = step as f32 * 3.4 + 0.31;
        match step % 4 {
            0 => (60.0 + way, 100.0 + (way * 0.7) % 40.0),
            1 => (100.0 - way * 0.2, 100.0 - way * 0.17),
            2 => (100.0 + way * 0.13, 80.0 + way * 0.5),
            _ => (250.0 + way * 0.5, 200.0 + way * 0.23),
        }
    });
    for (x, y) in places {
        let cut = panel.cut(&button(x, y), GAP, LIP);
        for point in points(&cut) {
            let gap = from_button(point, x, y) - RADIUS;
            assert!(gap > GAP - 0.05, "{gap} at {x}, {y}");
            assert!(panel.reach().grow(0.01).contains(point));
        }
        // What is left of a strip that has just parted is narrow for the next few pixels.
        let area = panel.reach();
        let sides = [x - area.x, area.right() - x, y - area.y, area.bottom() - y];
        let parted = sides.map(|side| (-4.0..14.0).contains(&(side - RADIUS - GAP)));
        let turn = sharpest_turn(&cut);
        assert!(
            turn < 60.0 || parted.contains(&true),
            "{turn} degrees at {x}, {y}"
        );
    }
}

#[test]
fn every_place_is_on_the_right_side() {
    let shapes = [
        Path::regular((0.0, 0.0), 50.0, 5),
        Path::rounded(Area::new(-60.0, -20.0, 120.0, 40.0), [6.0; 4]),
        Path::circle((0.0, 0.0), 40.0).hole(&Path::circle((0.0, 0.0), 34.0)),
    ];
    let base = panel().hole(&Path::circle((330.0, 220.0), 30.0));
    for (index, step) in (0..30).enumerate() {
        let (x, y) = (90.0 + step as f32 * 11.1, 110.0 + (step * 37 % 190) as f32);
        let shape = shapes[index % shapes.len()].clone().moved(x, y);
        let cut = base.cut(&shape, GAP, LIP);
        let whole = Cut {
            base: Edge::new(&base, base.reach().grow(200.0)),
            shape: Edge::new(&shape, base.reach().grow(200.0)),
            gap: GAP,
            lip: LIP,
            near: base.reach(),
            gaps: FastMap::default(),
            heights: FastMap::default(),
        };
        let outline = Edge::new(&cut, base.reach().grow(200.0));
        for place in 0..900 {
            let point = Point::new(
                95.3 + (place % 30) as f32 * 10.4,
                95.7 + (place / 30) as f32 * 7.1,
            );
            let height = whole.height(point);
            if height.abs() > 0.5 {
                assert_eq!(
                    height < 0.0,
                    outline.distance(point) < 0.0,
                    "{point:?} {step}"
                );
            }
        }
    }
}

#[test]
fn a_small_move_makes_a_small_change() {
    let panel = panel();
    let mut before = panel.cut(&button(250.0, 60.0), GAP, LIP);
    for step in 1..280 {
        let y = 60.0 + step as f32 * 0.5;
        let after = panel.cut(&button(250.0, y), GAP, LIP);
        // While the last bit of a thin strip goes away, its ends run off quickly.
        let is_parting = after.outline(1.0).parts().len() != before.outline(1.0).parts().len();
        if !is_parting {
            for point in points(&after) {
                let moved = distance(&before, point);
                assert!(moved < 6.0, "{moved} at {y}");
            }
        }
        before = after;
    }
}

#[test]
fn several_shapes_can_be_cut_one_after_the_other() {
    let cut = panel()
        .cut(&button(200.0, 200.0), GAP, LIP)
        .cut(&button(290.0, 200.0), GAP, LIP);
    assert_eq!(cut.outline(1.0).parts().len(), 2);
    // Nothing is left between them, and both sides are.
    assert!(!cut.contains(Point::new(245.0, 200.0)));
    assert!(cut.contains(Point::new(120.0, 200.0)) && cut.contains(Point::new(380.0, 200.0)));
}

#[test]
fn a_part_with_the_shape_on_both_sides_is_no_edge() {
    let inner = Path::rounded(Area::new(150.0, 150.0, 200.0, 100.0), [0.0; 4]);
    let layered = panel().and(&inner);
    let cut = layered.cut(&button(150.0, 200.0), GAP, LIP);
    assert!(cut.contains(Point::new(300.0, 200.0)));
    assert!(!cut.contains(Point::new(150.0, 200.0)));
}

#[test]
fn the_far_side_stays_when_only_a_corner_is_touched() {
    // Here the base enters the changed cells just where they end.
    let cut = panel().cut(&Path::circle((34.0, 104.0), 47.96), GAP, LIP);
    assert!(cut.contains(Point::new(380.0, 200.0)));

    let far = Point::new(390.0, 280.0);
    for step in 0..400 {
        let turn = step as f32 / 400.0 * std::f32::consts::TAU;
        let place = (200.0 + 170.0 * turn.cos(), 180.0 + 130.0 * turn.sin());
        if from_button(far, place.0, place.1) < RADIUS + GAP + LIP * 2.0 {
            continue;
        }
        let cut = panel().cut(&button(place.0, place.1), GAP, LIP);
        assert!(cut.contains(far), "lost at {place:?}");
    }
}
