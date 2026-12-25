//! What the eyes in a chair see: points in the house become points in a round picture.

use kroma::{Path, Point};

/// Meters: to the right, up from the stage's floor, and away from the audience behind its edge.
pub type Place = [f32; 3];

/// What everybody looks at.
const AIM: Place = [0.0, 2.7, 2.5];
/// Nothing closer to the eyes than this is drawn.
const NEAREST: f32 = 0.35;
/// Far chairs see a smaller stage, but the picture brings it part of the way closer, as opera
/// glasses do. 1 would undo the whole distance.
const CLOSER: f32 = 0.86;
const LENS: f32 = 0.98;

pub struct Eyes {
    from: Place,
    right: Place,
    up: Place,
    ahead: Place,
    middle: Point,
    /// Picture units for something one meter wide that is one meter away.
    zoom: f32,
}

impl Eyes {
    /// Eyes at a place, whose picture has this middle and radius.
    pub fn new(from: Place, middle: Point, radius: f32) -> Self {
        let far = minus(AIM, from);
        let distance = dot(far, far).sqrt();
        let ahead = far.map(|part| part / distance);
        let flat = ahead[0].hypot(ahead[2]).max(0.01);
        let right = [ahead[2] / flat, 0.0, -ahead[0] / flat];
        Self {
            from,
            right,
            up: cross(ahead, right),
            ahead,
            middle,
            zoom: radius * LENS * (distance / 6.0).powf(CLOSER),
        }
    }

    /// The outline of a flat shape as it looks from here. Parts behind the eyes are left out.
    pub fn shape(&self, corners: impl IntoIterator<Item = Place>) -> Path {
        let seen: Vec<Place> = corners.into_iter().map(|at| self.turned(at)).collect();
        let mut points = Vec::with_capacity(seen.len() + 2);
        for (index, &[x, y, depth]) in seen.iter().enumerate() {
            let [last_x, last_y, last_depth] = seen[(index + seen.len() - 1) % seen.len()];
            if (depth < NEAREST) != (last_depth < NEAREST) {
                let share = (NEAREST - last_depth) / (depth - last_depth);
                let cut = |from: f32, to: f32| from + (to - from) * share;
                points.push(self.pictured([cut(last_x, x), cut(last_y, y), NEAREST]));
            }
            if depth >= NEAREST {
                points.push(self.pictured([x, y, depth]));
            }
        }
        if points.len() < 3 {
            return Path::new();
        }
        Path::polygon(&points)
    }

    /// Where a point is in the picture, and how large a meter is there. None behind the eyes.
    pub fn spot(&self, at: Place) -> Option<(Point, f32)> {
        let seen = self.turned(at);
        (seen[2] >= NEAREST).then(|| (self.pictured(seen), self.zoom / seen[2]))
    }

    fn turned(&self, at: Place) -> Place {
        let far = minus(at, self.from);
        [
            dot(far, self.right),
            dot(far, self.up),
            dot(far, self.ahead),
        ]
    }

    fn pictured(&self, [x, y, depth]: Place) -> Point {
        Point::new(
            self.middle.x + x / depth * self.zoom,
            self.middle.y - y / depth * self.zoom,
        )
    }
}

fn minus(a: Place, b: Place) -> Place {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: Place, b: Place) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Place, b: Place) -> Place {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
