//! Programs for the GPU that an app brings itself, and what it hands to them.

use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::color::Color;
use crate::geometry::{Area, Point, Size};
use crate::hash::FastHasher;
use crate::image::Image;

/**
    A program that works out the color of every pixel of a shape. It is written in WGSL, the
    language of WebGPU, and has one function that Kroma calls:

    ```wgsl
    fn shade(spot: Spot) -> vec4f {
        let glow = 0.5 + 0.5 * sin(spot.place.x * 6.0 + spot.time);
        return vec4f(values.tint.rgb * glow, 1.0);
    }
    ```

    The answer is red, green, blue and opacity from 0 to 1, as in [`Color`]. `spot` says which
    pixel it is:

    - `place`: from 0 to 1 across and down the shape.
    - `point`: the same in logical pixels.
    - `size`: how large the shape is, in logical pixels.
    - `pixel`: the size of one physical pixel, in logical ones.
    - `time`: seconds since the app started, for a [`Shader::moving`] one.

    A program can also look at what was drawn behind its shape, for glass that bends the light:

    - `backdrop(spot.place)` is the color behind that place, as a `vec4f`.
    - `backdrop_soft(spot.place, 12.0)` is the same, blurred. The number is how wide a sharp edge
      gets, in logical pixels.

    Everything else comes from [`Inputs`]. A mistake in the program never ends the app: it is
    printed with its line, and the shape is filled with a loud pink until it is gone.
*/
#[derive(Clone, Debug)]
pub struct Shader {
    code: Arc<str>,
    key: u64,
    moves: bool,
    looks_behind: bool,
}

/// Two programs are the same if their code is.
impl PartialEq for Shader {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key && self.moves == other.moves
    }
}

impl Shader {
    /// A program that only gives new colors when its inputs change.
    pub fn new(code: impl Into<Arc<str>>) -> Self {
        let code = code.into();
        let mut hasher = FastHasher::default();
        code.hash(&mut hasher);
        Self {
            key: hasher.finish(),
            looks_behind: looks_behind(&code),
            code,
            moves: false,
        }
    }

    /**
        A program that uses the time. While its shape is on screen, the window is drawn over and
        over. It rests when nobody can see the window, and stands still for people who turned
        movement off in their system.
    */
    pub fn moving(code: impl Into<Arc<str>>) -> Self {
        Self {
            moves: true,
            ..Self::new(code)
        }
    }

    /// What it is written in.
    pub fn code(&self) -> &str {
        &self.code
    }

    /// The same number for the same program.
    pub fn key(&self) -> u64 {
        self.key
    }

    /// Whether it uses what was drawn behind its shape.
    pub fn looks_behind(&self) -> bool {
        self.looks_behind
    }

    /// Whether it uses the time.
    pub fn is_moving(&self) -> bool {
        self.moves
    }
}

/// The names a program calls to see what is behind it.
const BACKDROP: [&str; 2] = ["backdrop", "backdrop_soft"];

/// Whether a program calls one of those, and hasn't got one of its own.
fn looks_behind(code: &str) -> bool {
    let is_letter = |letter: char| letter.is_alphanumeric() || letter == '_';
    let calls = |name: &str| {
        code.match_indices(name).any(|(at, _)| {
            let is_whole = !code[..at].ends_with(is_letter);
            is_whole && code[at + name.len()..].trim_start().starts_with('(')
        })
    };
    let makes = |name: &str| {
        let mut functions = code.match_indices("fn ");
        functions.any(|(at, _)| {
            let rest = code[at + 3..].trim_start().strip_prefix(name);
            rest.is_some_and(|rest| !rest.starts_with(is_letter))
        })
    };
    BACKDROP.iter().any(|name| calls(name)) && !BACKDROP.iter().any(|name| makes(name))
}

/**
    What a shader gets from the app. Each thing has a name of its own, and the shader uses it by
    that name:

    ```
    # use kroma_core::image::Image;
    # use kroma_core::shader::{Grid, Inputs};
    # let photo = Image::from_rgba(1, 1, vec![0; 4]).unwrap();
    let inputs = Inputs::new()
        .set("depth", 0.4)
        .set("light", (120.0, 60.0))
        .image("photo", &photo)
        .grid("waves", &Grid::from_fn(64, 32, |x, y| [x as f32, y as f32, 0.0, 0.0]));
    ```

    - `values.depth` is an `f32`, and `values.light` a `vec2f`. A color is a `vec4f`.
    - `photo(spot.place)` is the color of the picture there, as a `vec4f`. The picture fills the
      shape without being squeezed. `photo_soft(spot.place, 3.0)` blurs it: every whole step makes
      the pixels it is mixed from twice as large.
    - `waves(spot.place)` is a `vec4f` too, blended smoothly between the cells of the grid.
*/
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Inputs {
    values: Vec<(&'static str, Number)>,
    textures: Vec<(&'static str, Texture)>,
    area: Option<Area>,
}

/// One value for a shader.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Number {
    /// An `f32`.
    One(f32),
    /// A `vec2f`.
    Two([f32; 2]),
    /// A `vec4f`.
    Four([f32; 4]),
}

/// Something a shader looks up colors or numbers in.
#[derive(Clone, Debug, PartialEq)]
pub enum Texture {
    /// A picture, and where the whole of it would be. Without that, it fills the shape.
    Image(Image, Option<Area>),
    /// A grid of numbers, stretched over the shape.
    Grid(Grid),
}

impl Inputs {
    /// Nothing yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a number, a point, a size or a color.
    pub fn set(mut self, name: &'static str, value: impl Into<Number>) -> Self {
        self.values.push((name, value.into()));
        self
    }

    /// Adds a picture that fills the shape. What doesn't fit is cut off, not squeezed.
    pub fn image(self, name: &'static str, image: &Image) -> Self {
        self.texture(name, Texture::Image(image.clone(), None))
    }

    /// Adds a picture as if the whole of it were stretched over an area of the window.
    pub fn image_over(self, name: &'static str, image: &Image, area: Area) -> Self {
        self.texture(name, Texture::Image(image.clone(), Some(area)))
    }

    /// Adds a grid of numbers, stretched over the shape.
    pub fn grid(self, name: &'static str, grid: &Grid) -> Self {
        self.texture(name, Texture::Grid(grid.clone()))
    }

    /**
        Sets which area `place` counts across. Without it, that is the smallest one around the
        shape. It keeps things where they are when the shape itself changes.
    */
    pub fn over(mut self, area: Area) -> Self {
        self.area = Some(area);
        self
    }

    /// The values in order.
    pub fn values(&self) -> &[(&'static str, Number)] {
        &self.values
    }

    /// The pictures and grids in order.
    pub fn textures(&self) -> &[(&'static str, Texture)] {
        &self.textures
    }

    /// The area that was set.
    pub fn area(&self) -> Option<Area> {
        self.area
    }

    fn texture(mut self, name: &'static str, texture: Texture) -> Self {
        self.textures.push((name, texture));
        self
    }
}

impl From<f32> for Number {
    fn from(number: f32) -> Self {
        Self::One(number)
    }
}

impl From<(f32, f32)> for Number {
    fn from((x, y): (f32, f32)) -> Self {
        Self::Two([x, y])
    }
}

impl From<Point> for Number {
    fn from(point: Point) -> Self {
        Self::Two([point.x, point.y])
    }
}

impl From<Size> for Number {
    fn from(size: Size) -> Self {
        Self::Two([size.width, size.height])
    }
}

impl From<Color> for Number {
    fn from(color: Color) -> Self {
        Self::Four([color.red, color.green, color.blue, color.opacity])
    }
}

impl From<[f32; 4]> for Number {
    fn from(numbers: [f32; 4]) -> Self {
        Self::Four(numbers)
    }
}

/**
    A table of numbers that a shader can look up, four in each cell. That is how something an app
    works out itself gets on screen, such as heights of water, heat or sound. Copies share the
    same numbers. A cell keeps about three digits.
*/
#[derive(Clone, Debug)]
pub struct Grid {
    id: u64,
    width: u32,
    height: u32,
    cells: Arc<[[f32; 4]]>,
}

/// Two grids are the same if one is a copy of the other. Their numbers aren't compared.
impl PartialEq for Grid {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Grid {
    /// Asks for the numbers of every cell, row by row.
    pub fn from_fn(width: u32, height: u32, mut cell: impl FnMut(u32, u32) -> [f32; 4]) -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(1);
        let mut cells = Vec::with_capacity(width as usize * height as usize);
        for y in 0..height {
            cells.extend((0..width).map(|x| cell(x, y)));
        }
        Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            width,
            height,
            cells: cells.into(),
        }
    }

    /// A number no other grid in this program has.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Cells in each row.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// How many rows there are.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// The numbers, row by row.
    pub fn cells(&self) -> &[[f32; 4]] {
        &self.cells
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_program_is_the_same_shader() {
        let (one, other) = (Shader::new("one"), Shader::moving("one"));
        assert_eq!(one.key(), other.key());
        assert_ne!(one.key(), Shader::new("other").key());
        assert!(other.is_moving() && !one.is_moving());
    }

    #[test]
    fn a_grid_goes_row_by_row() {
        let grid = Grid::from_fn(3, 2, |x, y| [x as f32, y as f32, 0.0, 0.0]);
        assert_eq!((grid.width(), grid.height()), (3, 2));
        assert_eq!(grid.cells()[4], [1.0, 1.0, 0.0, 0.0]);
        assert!(Grid::from_fn(0, 5, |_, _| [0.0; 4]).cells().is_empty());
    }
}
