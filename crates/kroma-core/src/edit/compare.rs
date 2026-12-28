//! What two versions of a text have in common.

/// Bytes that are compared at once.
const STRIDE: usize = 64;

/**
    How many bytes two texts share at the start and at the end, in whole letters. They may share up
    to a hundred more, because a quick answer is worth more here than an exact one. The two parts
    never overlap in either text.
*/
pub(super) fn shared_ends(one: &str, other: &str) -> (usize, usize) {
    let (left, right) = (one.as_bytes(), other.as_bytes());
    let (one_start, other_start) = (left.as_chunks::<STRIDE>().0, right.as_chunks::<STRIDE>().0);
    let head = one_start
        .iter()
        .zip(other_start)
        .take_while(|(left, right)| left == right)
        .count();
    let (one_end, other_end) = (
        left.as_rchunks::<STRIDE>().1,
        right.as_rchunks::<STRIDE>().1,
    );
    let tail = one_end
        .iter()
        .rev()
        .zip(other_end.iter().rev())
        .take_while(|(left, right)| left == right)
        .count();
    let head = one.floor_char_boundary(head * STRIDE);
    // In a row of equal letters, the same ones can count for both ends.
    let tail = (tail * STRIDE).min(one.len().min(other.len()) - head);
    (head, one.len() - one.ceil_char_boundary(one.len() - tail))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ends_are_the_same_and_never_overlap() {
        let long = "déjà vu, ".repeat(40);
        let mut other = long.clone();
        other.insert_str(long.floor_char_boundary(200), "né");
        for (one, other) in [
            (long.as_str(), other.as_str()),
            (&other, &long),
            (&long, &long),
            (&long, ""),
            (&long[..89], &long),
        ] {
            let (head, tail) = shared_ends(one, other);
            assert_eq!(one[..head], other[..head]);
            assert_eq!(one[one.len() - tail..], other[other.len() - tail..]);
            assert!(head + tail <= one.len().min(other.len()));
        }
        let (head, tail) = shared_ends(&long, &other);
        assert!(head > 100 && head + tail > long.len() - 150);
    }
}
