//! What the Tab key does to the lines of a text.

use std::ops::Range;

use super::TAB;

/// Spaces from the end of some letters to the next stop, as if the line had a stop every four.
pub(super) fn up_to_next_stop(text: &str, index: usize) -> String {
    let start = line_start(text, index);
    let before = text[start..index].chars().count();
    TAB[before % TAB.len()..].to_owned()
}

/// Whole lines that were moved to the right or back.
pub(super) struct Indented {
    /// The lines, in the text as it was.
    pub lines: Range<usize>,
    /// What to put there.
    pub text: String,
    /// Where each line that moved started, and how many bytes it lost or got at its start.
    moves: Vec<(usize, usize)>,
    back: bool,
}

impl Indented {
    /// Moves every line that a part of the text touches. Nothing if none of them can move.
    pub fn new(text: &str, part: Range<usize>, back: bool) -> Option<Self> {
        // A selection that ends right at the start of a line doesn't look as if it had that line.
        let last = if part.is_empty() || !text[..part.end].ends_with('\n') {
            part.end
        } else {
            part.end - 1
        };
        let end = text[last..].find('\n').map_or(text.len(), |at| last + at);
        let lines = line_start(text, part.start)..end;
        let mut indented = Self {
            lines: lines.clone(),
            text: String::new(),
            moves: Vec::new(),
            back,
        };
        let mut start = lines.start;
        for line in text[lines].split_inclusive('\n') {
            let bytes = if back { blank(line) } else { added(line) };
            if bytes > 0 {
                indented.moves.push((start, bytes));
            }
            if back {
                indented.text.push_str(&line[bytes..]);
            } else {
                indented.text.push_str(&TAB[..bytes]);
                indented.text.push_str(line);
            }
            start += line.len();
        }
        (!indented.moves.is_empty()).then_some(indented)
    }

    /// Where a place in the old text is now.
    pub fn place(&self, index: usize) -> usize {
        let before = self.moves.iter().take_while(|(start, _)| *start < index);
        before.fold(index, |now, &(start, bytes)| {
            if self.back {
                now - bytes.min(index - start)
            } else {
                now + bytes
            }
        })
    }
}

fn line_start(text: &str, index: usize) -> usize {
    text[..index].rfind('\n').map_or(0, |at| at + 1)
}

/// How much of the blank space at the start of a line goes when it moves back.
fn blank(line: &str) -> usize {
    if line.starts_with('\t') {
        return 1;
    }
    let spaces = line.bytes().take_while(|&byte| byte == b' ');
    spaces.count().min(TAB.len())
}

/// An empty line stays empty.
fn added(line: &str) -> usize {
    if line.trim_end_matches('\n').is_empty() {
        0
    } else {
        TAB.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stops_are_four_letters_apart() {
        for (before, spaces) in [
            ("", 4),
            ("a", 3),
            ("é\u{e9}b", 1),
            ("abcd", 4),
            ("x\nab", 2),
        ] {
            assert_eq!(up_to_next_stop(before, before.len()).len(), spaces);
        }
    }

    #[test]
    fn touched_lines_move_together_and_places_move_with_them() {
        let text = "if x {\n  y();\n\n}\nend";
        let there = Indented::new(text, 3..text.len() - 3, false).expect("lines move");
        assert_eq!(there.text, "    if x {\n      y();\n\n    }");
        assert_eq!(there.lines, 0..text.len() - 4);
        // The start of the first line stays, and everything after it goes along.
        assert_eq!([0, 3, 9].map(|index| there.place(index)), [0, 7, 17]);

        let back = Indented::new("\ta\n  b\nc", 2..8, true).expect("lines move");
        assert_eq!(back.text, "a\nb\nc");
        assert_eq!(
            [0, 1, 2, 4, 7].map(|index| back.place(index)),
            [0, 0, 1, 2, 4]
        );
        assert!(Indented::new("a\nb", 0..3, true).is_none());
    }
}
