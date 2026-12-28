//! Numbers the fonts that text on screen uses, so the rest of Kroma never holds a font file.

use super::Mark;
use std::collections::HashMap;

use parley::FontData;
use parley::fontique::Blob;
use parley::layout::Run;
use swash::zeno::{Angle, Transform};
use swash::{CacheKey, FontRef};

/// A font at one weight and slant.
pub(crate) struct Face {
    file: Blob<u8>,
    offset: u32,
    key: CacheKey,
    weights: Vec<i16>,
    embolden: bool,
    slant: Option<f32>,
}

/// Bold that a font lacks is faked by growing its letters by this share of their size.
const FAKE_BOLD: f32 = 1.0 / 28.0;

impl Face {
    pub fn font(&self) -> FontRef<'_> {
        FontRef {
            data: self.file.as_ref(),
            offset: self.offset,
            key: self.key,
        }
    }

    /// Settings of a variable font, such as how bold it is.
    pub fn weights(&self) -> impl Iterator<Item = i16> {
        self.weights.iter().copied()
    }

    /// How many pixels to grow the letters by.
    pub fn embolden(&self, size: f32) -> f32 {
        if self.embolden { size * FAKE_BOLD } else { 0.0 }
    }

    /// Leans the letters if the font has no slanted ones.
    pub fn slant(&self) -> Option<Transform> {
        self.slant
            .map(|degrees| Transform::skew(Angle::from_degrees(degrees), Angle::ZERO))
    }
}

#[derive(Eq, Hash, PartialEq)]
struct FaceKey {
    file: u64,
    index: u32,
    weights: Vec<i16>,
    embolden: bool,
    slant: Option<u32>,
}

#[derive(Default)]
pub(crate) struct Faces {
    faces: Vec<Face>,
    numbers: HashMap<FaceKey, u32>,
}

impl Faces {
    /// The number of the face a run of letters uses.
    pub fn number(&mut self, run: &Run<Mark>) -> u32 {
        let FontData { data, index } = run.font();
        let weights: Vec<i16> = run
            .normalized_coords()
            .iter()
            .map(|part| part.to_bits())
            .collect();
        let (embolden, slant) = (run.synthesis().embolden(), run.synthesis().skew());
        let key = FaceKey {
            file: data.id(),
            index: *index,
            weights: weights.clone(),
            embolden,
            slant: slant.map(f32::to_bits),
        };
        *self.numbers.entry(key).or_insert_with(|| {
            // A file the text engine could shape with is one that can be opened here too.
            let font = FontRef::from_index(data.as_ref(), *index as usize);
            let (offset, key) = font.map_or((0, CacheKey::new()), |font| (font.offset, font.key));
            self.faces.push(Face {
                file: data.clone(),
                offset,
                key,
                weights,
                embolden,
                slant,
            });
            (self.faces.len() - 1) as u32
        })
    }

    pub fn get(&self, number: u32) -> Option<&Face> {
        self.faces.get(number as usize)
    }
}
