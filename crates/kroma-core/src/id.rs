//! Names that stay the same for an element from one frame to the next.

use std::hash::{Hash, Hasher};

use crate::hash::FastHasher;

/// Identifies one element across frames.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, PartialOrd, Ord)]
pub struct Id(u64);

impl Id {
    /// The window itself, which every other element sits in.
    pub const ROOT: Self = Self(1);

    /// The identity of a child, from its parent and anything that tells it from its siblings.
    pub fn child(self, key: impl Hash) -> Self {
        let mut hasher = FastHasher::default();
        self.0.hash(&mut hasher);
        key.hash(&mut hasher);
        // 0 and 1 are kept free, for outside systems that use 0 for "none" and for the root.
        Self(hasher.finish().max(2))
    }

    /// The raw number, for systems outside Kroma that need one.
    pub fn number(self) -> u64 {
        self.0
    }

    /// Rebuilds an identity from [`Id::number`].
    pub fn from_number(number: u64) -> Self {
        Self(number)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn children_differ_by_key_and_by_parent() {
        let first = Id::ROOT.child(0);
        assert_eq!(first, Id::ROOT.child(0));
        assert_ne!(first, Id::ROOT.child(1));
        assert_ne!(first.child(0), Id::ROOT.child(1).child(0));
    }
}
