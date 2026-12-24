//! Quick hashing for names and texts that only live inside the app.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// A map for keys that nobody outside the app picks.
pub(crate) type FastMap<Key, Value> = HashMap<Key, Value, BuildHasherDefault<FastHasher>>;

/**
    Mixes eight bytes at a time with one wide multiplication. Rust's own hasher also protects
    against strangers who send keys that clash on purpose. No stranger can do that here, and the
    protection takes a tenth of the time of a large window.
*/
#[derive(Clone, Copy)]
pub(crate) struct FastHasher(u64);

/// Digits of pi and of the golden ratio, which have no pattern to clash with.
const START: u64 = 0x243f_6a88_85a3_08d3;
const FACTOR: u64 = 0x9e37_79b9_7f4a_7c15;

impl Default for FastHasher {
    fn default() -> Self {
        Self(START)
    }
}

impl Hasher for FastHasher {
    fn write(&mut self, bytes: &[u8]) {
        let (words, rest) = bytes.as_chunks();
        for word in words {
            self.write_u64(u64::from_le_bytes(*word));
        }
        let mut last = [0; size_of::<u64>()];
        last[..rest.len()].copy_from_slice(rest);
        // The length tells "a" from "a\0".
        self.write_u64(u64::from_le_bytes(last) ^ (bytes.len() as u64).rotate_right(8));
    }

    fn write_u8(&mut self, number: u8) {
        self.write_u64(u64::from(number));
    }

    fn write_u32(&mut self, number: u32) {
        self.write_u64(u64::from(number));
    }

    fn write_u64(&mut self, number: u64) {
        let product = u128::from(self.0 ^ number) * u128::from(FACTOR);
        self.0 = (product as u64) ^ ((product >> 64) as u64).wrapping_add(START);
    }

    fn write_usize(&mut self, number: usize) {
        self.write_u64(number as u64);
    }

    fn finish(&self) -> u64 {
        // One more round, because maps look at the highest and the lowest bits.
        let mut last = *self;
        last.write_u64(FACTOR);
        last.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::hash::Hash;

    fn hash(value: impl Hash) -> u64 {
        let mut hasher = FastHasher::default();
        value.hash(&mut hasher);
        hasher.finish()
    }

    #[test]
    fn similar_keys_never_clash() {
        let mut seen = HashSet::new();
        for number in 0..100_000_u64 {
            assert!(seen.insert(hash(number)));
            assert!(seen.insert(hash(("row", number as usize))));
        }
        for text in ["", "a", "a\0", "ab", "abcdefgh", "abcdefgh\0", "bacdefgh"] {
            assert!(seen.insert(hash(text)), "{text:?}");
        }
    }

    #[test]
    fn maps_get_an_even_spread() {
        const PLACES: usize = 128;
        let mut counts = [[0; PLACES]; 2];
        for number in 0..PLACES as u64 * 100 {
            let hash = hash(number);
            counts[0][(hash % PLACES as u64) as usize] += 1;
            counts[1][(hash >> (u64::BITS - PLACES.ilog2())) as usize] += 1;
        }
        for count in counts.as_flattened() {
            assert!((50..150).contains(count), "{count} keys in one place");
        }
    }
}
