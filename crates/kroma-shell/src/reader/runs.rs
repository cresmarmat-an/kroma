//! Cuts a text into the short pieces that screen readers move the caret through.

use accesskit::{Node, NodeId, Role as ReaderRole, TextPosition, TextSelection};
use kroma_core::id::Id;
use kroma_core::typing::Selection;

/// The library counts the letters of a piece in one byte, so a longer line needs several pieces.
const MOST_LETTERS: usize = 250;
/// A text is described again after every change. Of a very long one, this many pieces before and
/// after the caret are enough to read on from there.
const MOST_BESIDE_CARET: usize = 1000;
/// Sets the pieces of an element apart from the elements inside it.
const RUN: &str = "text run";

/// A part of a text on one line. The line break belongs to it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Run<'a> {
    /// Which piece of the whole text it is.
    number: usize,
    /// Where it starts in the text.
    start: usize,
    text: &'a str,
    /// Whether the same line goes on in the next piece.
    goes_on: bool,
}

/// The pieces of the text of one element, as far as a screen reader hears about them.
pub(super) struct Runs<'a> {
    owner: Id,
    runs: Vec<Run<'a>>,
    /// Whether these are all pieces of the text.
    pub is_whole: bool,
}

impl<'a> Runs<'a> {
    /// Cuts the text of an element. There is always a piece, because the caret has to be in one.
    pub fn new(owner: Id, text: &'a str, caret: usize) -> Self {
        let mut runs = cut(text);
        let count = runs.len();
        let at = place_in(&runs, caret);
        runs.truncate(at + 1 + MOST_BESIDE_CARET);
        runs.drain(..at.saturating_sub(MOST_BESIDE_CARET));
        Self {
            owner,
            is_whole: runs.len() == count,
            runs,
        }
    }

    /// The nodes to put inside the element.
    pub fn nodes(&self) -> Vec<(NodeId, Node)> {
        let mut nodes = Vec::with_capacity(self.runs.len());
        for (index, run) in self.runs.iter().enumerate() {
            let mut node = Node::new(ReaderRole::TextRun);
            node.set_value(run.text);
            let lengths: Vec<u8> = letters(run.text)
                .map(|letter| u8::try_from(letter.len()).unwrap_or(u8::MAX))
                .collect();
            node.set_character_lengths(lengths);
            node.set_word_starts(word_starts(run.text));
            if let Some(next) = self.runs.get(index + 1).filter(|_| run.goes_on) {
                node.set_next_on_line(self.id(next));
            }
            let before = index.checked_sub(1).map(|before| &self.runs[before]);
            if let Some(before) = before.filter(|before| before.goes_on) {
                node.set_previous_on_line(self.id(before));
            }
            nodes.push((self.id(run), node));
        }
        nodes
    }

    /// Says where a selection is in the pieces.
    pub fn selected(&self, selection: Selection) -> TextSelection {
        TextSelection {
            anchor: self.position(selection.anchor),
            focus: self.position(selection.caret),
        }
    }

    /// Turns a selection in the pieces back into one in the text, if they are still there.
    pub fn selection(&self, selected: &TextSelection) -> Option<Selection> {
        Some(Selection {
            anchor: self.index(&selected.anchor)?,
            caret: self.index(&selected.focus)?,
        })
    }

    fn id(&self, run: &Run) -> NodeId {
        NodeId(self.owner.child((RUN, run.number)).number())
    }

    fn position(&self, index: usize) -> TextPosition {
        let run = &self.runs[place_in(&self.runs, index)];
        let inside = index.saturating_sub(run.start);
        let mut end = 0;
        let before = letters(run.text).take_while(|letter| {
            end += letter.len();
            end <= inside
        });
        TextPosition {
            character_index: before.count(),
            node: self.id(run),
        }
    }

    fn index(&self, position: &TextPosition) -> Option<usize> {
        let run = self.runs.iter().find(|run| self.id(run) == position.node)?;
        let before = letters(run.text).take(position.character_index);
        Some(run.start + before.map(str::len).sum::<usize>())
    }
}

fn cut(text: &str) -> Vec<Run<'_>> {
    let mut runs = Vec::new();
    let mut start = 0;
    let mut add = |text, goes_on| {
        let number = runs.len();
        runs.push(Run {
            number,
            start,
            text,
            goes_on,
        });
        start += str::len(text);
    };
    for mut line in text.split_inclusive('\n') {
        while line.len() > MOST_LETTERS {
            let end: usize = letters(line).take(MOST_LETTERS).map(str::len).sum();
            if end == line.len() {
                break;
            }
            let (piece, rest) = line.split_at(end);
            add(piece, true);
            line = rest;
        }
        add(line, false);
    }
    // The caret can stand on the empty line below the last line break.
    if text.is_empty() || text.ends_with('\n') {
        add("", false);
    }
    runs
}

/// Which piece an index of the text is in. Between two pieces it is the second.
fn place_in(runs: &[Run], index: usize) -> usize {
    runs.partition_point(|run| run.start <= index)
        .saturating_sub(1)
}

/// The parts of a text that the caret steps over at once, such as an accent with its letter.
fn letters(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        let mut signs = rest.char_indices();
        let (_, mut last) = signs.next()?;
        let mut end = rest.len();
        for (at, sign) in signs {
            // More than this can't be told in one byte.
            let fits = at + sign.len_utf8() <= usize::from(u8::MAX);
            if !fits || !belongs_together(last, sign) {
                end = at;
                break;
            }
            last = sign;
        }
        let (letter, after) = rest.split_at(end);
        rest = after;
        Some(letter)
    })
}

/// Whether a sign goes on with the one before it: accents, parts of an emoji and line breaks.
fn belongs_together(before: char, sign: char) -> bool {
    const JOINER: char = '\u{200d}';
    let extends = matches!(sign,
        JOINER
        | '\u{0300}'..='\u{036f}'
        | '\u{1ab0}'..='\u{1aff}'
        | '\u{1dc0}'..='\u{1dff}'
        | '\u{20d0}'..='\u{20ff}'
        | '\u{fe00}'..='\u{fe0f}'
        | '\u{fe20}'..='\u{fe2f}'
        | '\u{1f3fb}'..='\u{1f3ff}'
    );
    extends && !before.is_control() || before == JOINER || (before, sign) == ('\r', '\n')
}

/// The letters of a piece that start a word. The space after a word belongs to it.
fn word_starts(text: &str) -> Vec<u8> {
    #[derive(PartialEq)]
    enum Kind {
        Space,
        Word,
        Sign,
    }
    let mut before = Kind::Space;
    let mut starts = Vec::new();
    for (index, letter) in letters(text).enumerate() {
        let first = letter.chars().next().unwrap_or(' ');
        let kind = if first.is_whitespace() {
            Kind::Space
        } else if first.is_alphanumeric() || first == '_' {
            Kind::Word
        } else {
            Kind::Sign
        };
        if kind != Kind::Space && kind != before {
            starts.extend(u8::try_from(index));
        }
        before = kind;
    }
    starts
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWNER: Id = Id::ROOT;

    fn there_and_back(text: &str, selection: Selection) -> Option<Selection> {
        let runs = Runs::new(OWNER, text, selection.caret);
        runs.selection(&runs.selected(selection))
    }

    #[test]
    fn every_place_in_a_text_has_one_in_its_pieces() {
        let long = "word ".repeat(400) + "\nend\r\n";
        for text in ["", "\n", "one\ntwo", "añ\u{303}b\n\nc", &long] {
            for (index, _) in text.char_indices().chain([(text.len(), ' ')]) {
                let is_inside = |start: usize| {
                    let rest = &text[start..];
                    letters(rest)
                        .next()
                        .is_some_and(|letter| start + letter.len() > index)
                };
                // Between a letter and its accent there is no place for a caret.
                if index > 0
                    && (0..index)
                        .rev()
                        .find(|at| text.is_char_boundary(*at))
                        .is_some_and(is_inside)
                {
                    continue;
                }
                let selection = Selection {
                    anchor: 0,
                    caret: index,
                };
                assert_eq!(there_and_back(text, selection), Some(selection), "{text:?}");
            }
        }
    }

    #[test]
    fn the_pieces_make_up_the_text() {
        let text = "é".repeat(600) + "\nshort\n";
        let runs = cut(&text);
        let whole: String = runs.iter().map(|run| run.text).collect();
        assert_eq!(whole, text);
        let ends: Vec<bool> = runs.iter().map(|run| run.goes_on).collect();
        assert_eq!(ends, [true, true, false, false, false]);
        assert!(runs.iter().all(|run| letters(run.text).count() <= 251));
    }

    #[test]
    fn a_very_long_text_is_cut_off_far_from_the_caret() {
        let text = "line\n".repeat(5000);
        let middle = text.len() / 2;
        let runs = Runs::new(OWNER, &text, middle);
        assert!(!runs.is_whole);
        assert_eq!(runs.runs.len(), 2 * MOST_BESIDE_CARET + 1);
        assert_eq!(
            there_and_back(&text, Selection::at(middle)),
            Some(Selection::at(middle))
        );
        // What is selected may start before the first piece.
        let selected = runs.selected(Selection {
            anchor: 0,
            caret: middle,
        });
        assert_eq!(selected.anchor.character_index, 0);
        assert!(Runs::new(OWNER, "short", 0).is_whole);
    }

    #[test]
    fn letters_keep_what_belongs_to_them() {
        let parts = |text| letters(text).collect::<Vec<_>>();
        assert_eq!(parts("e\u{301}a"), ["e\u{301}", "a"]);
        assert_eq!(parts("👩🏽\u{200d}🚀!"), ["👩🏽\u{200d}🚀", "!"]);
        assert_eq!(parts("a\r\n"), ["a", "\r\n"]);
        assert_eq!(parts("\n\u{301}"), ["\n", "\u{301}"]);
        let tower = "a".to_owned() + &"\u{301}".repeat(300);
        assert!(letters(&tower).all(|letter| letter.len() <= 255));
    }

    #[test]
    fn words_start_after_spaces_and_at_signs() {
        assert_eq!(word_starts("let my_x = 1;"), [0, 4, 9, 11, 12]);
        assert_eq!(word_starts("  in"), [2]);
    }
}
