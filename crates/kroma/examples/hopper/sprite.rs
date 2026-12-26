//! The pictures of an animation, and what a pencil or a bucket does to them.

use kroma::{Color, rgb};

pub const WIDTH: usize = 32;
pub const HEIGHT: usize = 24;
/// A place in a picture, from its top left corner.
pub type Cell = (usize, usize);

/// The number of the color that lets the paper through.
pub const CLEAR: u8 = 0;
pub const COLORS: usize = 16;

/// The colors that the frog starts with. The first one is never drawn.
const START: [Color; COLORS] = [
    rgb(0xffffff),
    rgb(0x1d3b2a),
    rgb(0x4f9d3a),
    rgb(0x8cc84b),
    rgb(0x2f6f35),
    rgb(0xf2e6b0),
    rgb(0xd3bd7c),
    rgb(0xffffff),
    rgb(0x17171a),
    rgb(0xc8453b),
    rgb(0xf08a2c),
    rgb(0xf8d24a),
    rgb(0x3f6fb5),
    rgb(0x9fd6ea),
    rgb(0x7a4b2b),
    rgb(0x8c8f96),
];
/// The letters of the file, in the order of their colors.
const LETTERS: &str = ".ogldcswk";

/// One picture: the number of a color for every cell.
#[derive(Clone, PartialEq)]
pub struct Frame([u8; WIDTH * HEIGHT]);

/// Cells of one color beside each other.
#[derive(Clone, Copy)]
pub struct Run {
    pub start: Cell,
    pub length: usize,
    pub color: u8,
}

impl Frame {
    fn read(rows: &[&str]) -> Self {
        let mut frame = Self([CLEAR; WIDTH * HEIGHT]);
        for (y, row) in rows.iter().take(HEIGHT).enumerate() {
            for (x, letter) in row.chars().take(WIDTH).enumerate() {
                let color = LETTERS.find(letter).unwrap_or_default();
                frame.0[y * WIDTH + x] = color as u8;
            }
        }
        frame
    }

    pub fn at(&self, (x, y): Cell) -> u8 {
        self.0[y * WIDTH + x]
    }

    /// Colors every cell between two places, so a fast hand leaves no gaps.
    pub fn line(&mut self, from: Cell, to: Cell, color: u8) {
        let distance = |from: usize, to: usize| to as f32 - from as f32;
        let (across, down) = (distance(from.0, to.0), distance(from.1, to.1));
        let steps = across.abs().max(down.abs()).max(1.0);
        for step in 0..=steps as usize {
            let part = step as f32 / steps;
            let x = (from.0 as f32 + across * part).round() as usize;
            let y = (from.1 as f32 + down * part).round() as usize;
            self.0[y * WIDTH + x] = color;
        }
    }

    /// Colors a cell and all of the same color that touch it.
    pub fn fill(&mut self, start: Cell, color: u8) {
        let old = self.at(start);
        if old == color {
            return;
        }
        let mut waiting = vec![start];
        while let Some((x, y)) = waiting.pop() {
            if self.at((x, y)) != old {
                continue;
            }
            self.0[y * WIDTH + x] = color;
            let beside = [
                (x.wrapping_sub(1), y),
                (x + 1, y),
                (x, y.wrapping_sub(1)),
                (x, y + 1),
            ];
            waiting.extend(beside.into_iter().filter(|&(x, y)| x < WIDTH && y < HEIGHT));
        }
    }

    /// Everything that has a color, in as few pieces as its rows allow.
    pub fn runs(&self) -> Vec<Run> {
        let mut runs: Vec<Run> = Vec::new();
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let color = self.at((x, y));
                match runs.last_mut() {
                    Some(run) if x > 0 && run.color == color && run.start.1 == y => run.length += 1,
                    _ => runs.push(Run {
                        start: (x, y),
                        length: 1,
                        color,
                    }),
                }
            }
        }
        runs.retain(|run| run.color != CLEAR);
        runs
    }
}

/// An animation and its colors. A change of a color shows in every picture.
#[derive(Clone, PartialEq)]
pub struct Sprite {
    pub frames: Vec<Frame>,
    pub colors: [Color; COLORS],
}

impl Sprite {
    pub fn frog() -> Self {
        // An empty line comes between two pictures, whatever ends the lines on this computer.
        let rows: Vec<&str> = include_str!("frog.txt").lines().collect();
        let frames = rows.split(|row| row.is_empty()).map(Frame::read);
        Self {
            frames: frames.collect(),
            colors: START,
        }
    }
}

/// How often you can go back.
const MOST_STEPS: usize = 200;

/// What the animation was before each change.
#[derive(Default)]
pub struct History {
    before: Vec<Sprite>,
    after: Vec<Sprite>,
}

impl History {
    /// Call it right before a change.
    pub fn remember(&mut self, sprite: &Sprite) {
        self.after.clear();
        if self.before.last() != Some(sprite) {
            self.before.push(sprite.clone());
        }
        if self.before.len() > MOST_STEPS {
            self.before.remove(0);
        }
    }

    pub fn undo(&mut self, sprite: &mut Sprite) {
        Self::step(&mut self.before, &mut self.after, sprite);
    }

    pub fn redo(&mut self, sprite: &mut Sprite) {
        Self::step(&mut self.after, &mut self.before, sprite);
    }

    pub fn can_undo(&self) -> bool {
        !self.before.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.after.is_empty()
    }

    fn step(from: &mut Vec<Sprite>, to: &mut Vec<Sprite>, sprite: &mut Sprite) {
        if let Some(other) = from.pop() {
            to.push(std::mem::replace(sprite, other));
        }
    }
}
