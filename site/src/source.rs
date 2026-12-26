//! Reads the programs that the pages show.

use std::fs;
use std::path::Path;

use crate::Result;

/// The text of a program, looked up among the lessons first and Kroma's own examples after.
pub fn read(site: &Path, name: &str) -> Result<String> {
    let places = [
        site.join(format!("lessons/examples/{name}.rs")),
        site.join(format!("../crates/kroma/examples/{name}.rs")),
    ];
    for place in &places {
        if place.exists() {
            // A checkout on Windows may have other line ends.
            return Ok(fs::read_to_string(place)?.replace("\r\n", "\n"));
        }
    }
    Err(format!("there is no program called {name}").into())
}

/// The program as a reader would write it, without the tests at its end.
pub fn without_tests(source: &str) -> &str {
    source
        .split("\n#[cfg(test)]")
        .next()
        .unwrap_or(source)
        .trim_end()
}

/**
    One item of a formatted program, such as `fn dial` or `const RING`, with the comments above
    it, moved to the left. It ends at the first line that closes it as far in as it began.
*/
pub fn item(source: &str, wanted: &str) -> Result<String> {
    let lines: Vec<_> = source.lines().collect();
    let is_wanted = |line: &&str| {
        let bare = line.trim_start().trim_start_matches("pub ");
        bare.strip_prefix(wanted).is_some_and(|rest| {
            !rest.starts_with(|next: char| next.is_alphanumeric() || next == '_')
        })
    };
    let missing = || format!("the program has no `{wanted}`");
    let named = lines.iter().position(is_wanted).ok_or_else(missing)?;
    let above = lines[..named].iter().rev();
    let attached = above.take_while(|line| line.trim_start().starts_with(['/', '#']));
    let start = named - attached.count();
    let indent = lines[named].len() - lines[named].trim_start().len();
    let closes = |line: &&str| {
        let is_as_far_in = line.len() - line.trim_start().len() == indent;
        let is_code = !line.trim_start().starts_with(['/', '#']);
        is_as_far_in && is_code && line.ends_with(['}', ';'])
    };
    let length = lines[named..].iter().position(closes).ok_or_else(missing)?;
    Ok(moved_left(&lines[start..=named + length], indent))
}

/// The lines from the first one with `from` in it to the next one with `to`, moved to the left.
pub fn stretch(source: &str, from: &str, to: &str) -> Result<String> {
    let missing = || format!("the program has no `{from}` with `{to}` after it");
    let lines: Vec<_> = source.lines().collect();
    let first = lines.iter().position(|line| line.contains(from));
    let first = first.ok_or_else(missing)?;
    let length = lines[first..].iter().position(|line| line.contains(to));
    let lines = &lines[first..=first + length.ok_or_else(missing)?];
    let indent = lines[0].len() - lines[0].trim_start().len();
    Ok(moved_left(lines, indent))
}

fn moved_left(lines: &[&str], indent: usize) -> String {
    let moved = lines.iter().map(|line| line.get(indent..).unwrap_or(""));
    moved.collect::<Vec<_>>().join("\n")
}

/**
    Which lines of `now` are not in `before`, keeping the order of both. A line that only moved
    further in is not new.
*/
pub fn new_lines(before: &str, now: &str) -> Vec<bool> {
    let old: Vec<_> = before.lines().map(str::trim).collect();
    let new: Vec<_> = now.lines().map(str::trim).collect();
    // The longest run of lines both have, from each place to the end.
    let mut shared = vec![vec![0_usize; new.len() + 1]; old.len() + 1];
    for (i, was) in old.iter().enumerate().rev() {
        for (j, is) in new.iter().enumerate().rev() {
            shared[i][j] = if was == is {
                shared[i + 1][j + 1] + 1
            } else {
                shared[i + 1][j].max(shared[i][j + 1])
            };
        }
    }
    let mut marks = vec![true; new.len()];
    let (mut i, mut j) = (0, 0);
    while i < old.len() && j < new.len() {
        if old[i] == new[j] {
            marks[j] = false;
            (i, j) = (i + 1, j + 1);
        } else if shared[i + 1][j] >= shared[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    marks
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROGRAM: &str = "\
/// How wide.
const WIDE: [f32; 2] = [
    1.0,
    2.0,
];

/// Draws.
fn draw_all() {}

/// Draws one.
fn draw() {
    if true {
        stop();
    }
}

impl Pen {
    /// Lifts it.
    fn lift(&mut self) {
        stop();
    }

    fn drop(self) {}
}
";

    #[test]
    fn an_item_comes_with_its_comment_and_ends_where_it_closes() -> Result {
        assert!(item(PROGRAM, "const WIDE")?.ends_with("2.0,\n];"));
        let draw = item(PROGRAM, "fn draw")?;
        assert!(draw.starts_with("/// Draws one.") && draw.ends_with("    }\n}"));
        assert!(item(PROGRAM, "fn dra").is_err());
        let lift = "/// Lifts it.\nfn lift(&mut self) {\n    stop();\n}";
        assert_eq!(item(PROGRAM, "fn lift")?, lift);
        Ok(())
    }

    #[test]
    fn a_stretch_moves_to_the_left() -> Result {
        assert_eq!(
            stretch(PROGRAM, "if true", "}")?,
            "if true {\n    stop();\n}"
        );
        assert!(stretch(PROGRAM, "if true", "nowhere").is_err());
        Ok(())
    }

    #[test]
    fn only_added_lines_are_new() {
        assert_eq!(
            new_lines("a\nb\nc", "a\nx\nb\nc\n}"),
            [false, true, false, false, true]
        );
        assert_eq!(new_lines("", "a"), [true]);
        assert!(new_lines("a", "").is_empty());
        assert_eq!(new_lines("a", "    a"), [false]);
    }
}
