//! Turns coefficients into colors.

use std::f32::consts::{FRAC_1_SQRT_2, PI};

use super::{BLOCK, Frame, Pixels, Plane, Wrong};

const SIDE: usize = 8;

/// Paints all planes over each other.
pub(super) fn paint(
    frame: &Frame,
    steps: &[Option<[i32; BLOCK]>; 4],
    is_rgb: bool,
) -> Result<Pixels, Wrong> {
    let waves = waves();
    let mut planes = Vec::with_capacity(frame.planes.len());
    for plane in &frame.planes {
        let steps = steps[plane.steps].ok_or("it lacks one of its tables")?;
        planes.push(Sheet::new(frame, plane, &steps, &waves));
    }
    let mut bytes = Vec::with_capacity(frame.width * frame.height * 4);
    let mut rows = vec![vec![0.0; frame.width]; planes.len()];
    for y in 0..frame.height {
        for (sheet, row) in planes.iter().zip(&mut rows) {
            sheet.stretch(frame, y, row);
        }
        for x in 0..frame.width {
            let [red, green, blue] = match &rows[..] {
                [first, second, third] if is_rgb => [first[x], second[x], third[x]],
                [light, blue, red] => {
                    let (blue, red) = (blue[x] - 128.0, red[x] - 128.0);
                    let light = light[x];
                    [
                        light + 1.402 * red,
                        light - 0.344_136 * blue - 0.714_136 * red,
                        light + 1.772 * blue,
                    ]
                }
                planes => [planes[0][x]; 3],
            };
            // Numbers outside of a byte become the nearest one.
            bytes.extend([red, green, blue].map(|part| part.round() as u8));
            bytes.push(u8::MAX);
        }
    }
    Ok(Pixels {
        width: frame.width as u32,
        height: frame.height as u32,
        bytes,
    })
}

/// The pixels of one plane, which often has fewer of them than the photo.
struct Sheet {
    across: usize,
    down: usize,
    columns: usize,
    /// How much of it belongs to the photo. What is beyond only fills the last blocks.
    width: usize,
    height: usize,
    pixels: Vec<f32>,
}

impl Sheet {
    fn new(frame: &Frame, plane: &Plane, steps: &[i32; BLOCK], waves: &Waves) -> Self {
        let columns = plane.columns * SIDE;
        let mut pixels = vec![0.0; columns * plane.rows * SIDE];
        for (index, block) in plane.blocks.iter().enumerate() {
            let (left, top) = (index % plane.columns * SIDE, index / plane.columns * SIDE);
            for (row, values) in unfold(block, steps, waves).iter().enumerate() {
                let start = (top + row) * columns + left;
                pixels[start..start + SIDE].copy_from_slice(values);
            }
        }
        Self {
            across: plane.across,
            down: plane.down,
            columns,
            width: (frame.width * plane.across).div_ceil(frame.across),
            height: (frame.height * plane.down).div_ceil(frame.down),
            pixels,
        }
    }

    /// One row as wide as the photo. Between two pixels of a small plane, the color runs smoothly.
    fn stretch(&self, frame: &Frame, y: usize, row: &mut [f32]) {
        if (self.across, self.down) == (frame.across, frame.down) {
            let start = y * self.columns;
            row.copy_from_slice(&self.pixels[start..start + row.len()]);
            return;
        }
        let onto = |place: usize, own: usize, most: usize, end: usize| {
            let at = ((place as f32 + 0.5) * own as f32 / most as f32 - 0.5).max(0.0);
            let low = (at as usize).min(end - 1);
            (low, (low + 1).min(end - 1), at - low as f32)
        };
        let (above, below, down) = onto(y, self.down, frame.down, self.height);
        let (above, below) = (above * self.columns, below * self.columns);
        for (x, value) in row.iter_mut().enumerate() {
            let (left, right, across) = onto(x, self.across, frame.across, self.width);
            let along = |start: usize| {
                let (from, to) = (self.pixels[start + left], self.pixels[start + right]);
                from + (to - from) * across
            };
            *value = along(above) + (along(below) - along(above)) * down;
        }
    }
}

/// How strong each of eight waves is at each of eight places.
type Waves = [[f32; SIDE]; SIDE];

fn waves() -> Waves {
    let mut waves = [[0.0; SIDE]; SIDE];
    for (number, wave) in waves.iter_mut().enumerate() {
        let strength = if number == 0 { FRAC_1_SQRT_2 } else { 1.0 } / 2.0;
        for (place, value) in wave.iter_mut().enumerate() {
            let angle = (2 * place + 1) as f32 * number as f32 * PI / 16.0;
            *value = strength * angle.cos();
        }
    }
    waves
}

/// Adds the waves of a block up, first down and then across.
fn unfold(block: &[i32; BLOCK], steps: &[i32; BLOCK], waves: &Waves) -> [[f32; SIDE]; SIDE] {
    let mut half = [[0.0; SIDE]; SIDE];
    for (index, (coefficient, step)) in block.iter().zip(steps).enumerate() {
        // Most coefficients of a photo are nothing.
        if *coefficient == 0 {
            continue;
        }
        let strength = coefficient.wrapping_mul(*step) as f32;
        let (column, wave) = (index % SIDE, &waves[index / SIDE]);
        for (row, value) in half.iter_mut().zip(wave) {
            row[column] += strength * value;
        }
    }
    half.map(|row| {
        let mut pixels = [128.0; SIDE];
        for (strength, wave) in row.iter().zip(waves) {
            for (pixel, value) in pixels.iter_mut().zip(wave) {
                *pixel += strength * value;
            }
        }
        pixels
    })
}
