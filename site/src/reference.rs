//! Lists what Kroma offers, read from the comments in its own source, so the list is never old.

use std::fs;
use std::path::Path;

use crate::Result;
use crate::highlight::{escape, rust};
use crate::readme;

const CRATES: [&str; 2] = ["kroma", "kroma-core"];
/// Starts and ends an example in a comment.
const FENCE: &str = "```";
const ONLINE: &str = "https://github.com/cresmarmat-an/kroma/blob/main/crates";

/// Something public that belongs to a type.
struct Entry {
    owner: String,
    kind: Kind,
    /// As a reader would write it, such as `slider(label, value, range)`.
    call: String,
    about: String,
    link: String,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Method,
    Field,
}

/// Every public method and field of Kroma.
pub struct Reference(Vec<Entry>);

impl Reference {
    pub fn read(site: &Path) -> Result<Self> {
        let mut entries = Vec::new();
        for name in CRATES {
            let folder = site.join("../crates").join(name).join("src");
            read_folder(&folder, &format!("{ONLINE}/{name}/src"), &mut entries)?;
        }
        Ok(Self(entries))
    }

    /// A list of one type's methods or fields.
    pub fn html(&self, owner: &str, kind: Kind) -> Result<String> {
        let rows: String = self
            .0
            .iter()
            .filter(|entry| entry.owner == owner && entry.kind == kind)
            .map(|entry| {
                format!(
                    r#"<div><dt><a href="{}"><code>{}</code></a></dt><dd>{}</dd></div>"#,
                    entry.link, entry.call, entry.about
                )
            })
            .collect();
        if rows.is_empty() {
            return Err(format!("Kroma has nothing public called {owner}").into());
        }
        Ok(format!(r#"<dl class="calls">{rows}</dl>"#))
    }
}

fn read_folder(folder: &Path, online: &str, entries: &mut Vec<Entry>) -> Result {
    let mut files = fs::read_dir(folder)?.collect::<std::io::Result<Vec<_>>>()?;
    files.sort_by_key(|file| file.path());
    for file in files {
        let path = file.path();
        let online = format!("{online}/{}", file.file_name().to_string_lossy());
        if path.is_dir() {
            read_folder(&path, &online, entries)?;
        } else if path.extension().is_some_and(|ending| ending == "rs") {
            read_file(&fs::read_to_string(&path)?, &online, entries);
        }
    }
    Ok(())
}

/// Goes through a formatted file, where the end of every item is a brace that isn't indented.
fn read_file(source: &str, online: &str, entries: &mut Vec<Entry>) {
    let mut owner = None;
    let mut about = Vec::new();
    let mut in_block = false;
    let mut only_android = false;
    let mut lines = source.lines().enumerate();
    while let Some((number, line)) = lines.next() {
        let bare = line.trim();
        if in_block {
            in_block = !bare.ends_with("*/");
            about.push(line.trim_end_matches("*/"));
            continue;
        }
        if let Some(words) = bare.strip_prefix("///") {
            about.push(words);
            continue;
        }
        if bare == "/**" {
            in_block = true;
            continue;
        }
        if bare.starts_with("#[") {
            only_android |= bare == r#"#[cfg(target_os = "android")]"#;
            continue;
        }
        if !line.is_empty() && !line.starts_with(' ') {
            owner = owner_of(line);
        }
        let kind_and_call = bare.strip_prefix("pub ").and_then(|rest| {
            let rest = rest.trim_start_matches("const ");
            let mut signature = rest.to_owned();
            if rest.starts_with("fn ") {
                while !signature.contains(['{', ';']) {
                    signature += lines.next()?.1.trim();
                }
                Some((Kind::Method, call(&signature)?))
            } else {
                let field = rest.strip_suffix(',')?.split_once(':')?.0;
                Some((Kind::Field, field.to_owned()))
            }
        });
        if let (Some(owner), Some((kind, call)), false) = (&owner, kind_and_call, only_android) {
            entries.push(Entry {
                owner: owner.clone(),
                kind,
                call: escape(&call),
                about: html(&about),
                link: format!("{online}#L{}", number + 1),
            });
        }
        about.clear();
        only_android = false;
    }
}

/// The type that a line such as `impl<'b> Ui<'_, 'b> {` or `pub struct Theme {` is about.
fn owner_of(line: &str) -> Option<String> {
    let rest = if let Some(rest) = line.strip_prefix("pub struct ") {
        rest
    } else {
        let rest = line.strip_prefix("impl")?;
        if rest.contains(" for ") {
            return None;
        }
        match rest.strip_prefix('<') {
            Some(rest) => rest.split_once("> ")?.1,
            None => rest.trim_start(),
        }
    };
    let name = rest.split(|c: char| !c.is_alphanumeric()).next()?;
    line.ends_with('{').then(|| name.to_owned())
}

/// Turns `fn slider(&mut self, label: impl AsRef<str>, ...) -> ... {` into `slider(label, ...)`.
fn call(signature: &str) -> Option<String> {
    let (name, rest) = signature.strip_prefix("fn ")?.split_once('(')?;
    let name = name.split('<').next()?;
    let mut depth = 0_i32;
    let mut parameters = vec![String::new()];
    let mut before = ' ';
    for letter in rest.chars() {
        match letter {
            ')' if depth == 0 => break,
            ',' if depth == 0 => parameters.push(String::new()),
            '(' | '<' | '[' => depth += 1,
            // The end of an arrow closes nothing.
            '>' if before == '-' => {}
            ')' | '>' | ']' => depth -= 1,
            _ if depth == 0 => parameters.last_mut()?.push(letter),
            _ => {}
        }
        before = letter;
    }
    let names: Vec<_> = parameters
        .iter()
        .filter_map(|parameter| parameter.split_once(':'))
        .map(|(name, _)| name.trim().trim_start_matches("mut "))
        .collect();
    Some(format!("{name}({})", names.join(", ")))
}

/// A comment as HTML, with its examples as code.
fn html(comment: &[&str]) -> String {
    let mut html = String::new();
    let mut words = String::new();
    let mut example: Option<Vec<&str>> = None;
    for line in unindented(comment) {
        let is_fence = line.starts_with(FENCE);
        match &mut example {
            Some(lines) if is_fence => {
                html += &code(lines);
                example = None;
            }
            Some(lines) => lines.push(line),
            None if is_fence => {
                html += &paragraph(&std::mem::take(&mut words));
                example = Some(Vec::new());
            }
            None if line.is_empty() => html += &paragraph(&std::mem::take(&mut words)),
            None => {
                words += line.trim();
                words.push(' ');
            }
        }
    }
    html + &paragraph(&words)
}

/// Lines without the space that all of them start with.
fn unindented<'a>(lines: &[&'a str]) -> Vec<&'a str> {
    let indent = |line: &&str| line.len() - line.trim_start().len();
    let written = lines.iter().filter(|line| !line.trim().is_empty());
    let shared = written.map(indent).min().unwrap_or(0);
    lines
        .iter()
        .map(|line| line.get(shared..).unwrap_or("").trim_end())
        .collect()
}

/// An example. As in Rust's own documentation, lines that start with # only make it compile.
fn code(lines: &[&str]) -> String {
    let shown: Vec<_> = lines
        .iter()
        .filter(|line| **line != "#" && !line.starts_with("# "))
        .copied()
        .collect();
    let lines: String = unindented(&shown)
        .into_iter()
        .map(|line| format!("<span class=\"line\">{}\n</span>", rust(line)))
        .collect();
    format!(
        r#"<div class="code"><pre class="listing" tabindex="0" role="group" aria-label="Example" data-panel><code>{lines}</code></pre></div>"#
    )
}

/// Words of a comment. Links between types become their words.
fn paragraph(comment: &str) -> String {
    let comment = comment.trim();
    if comment.is_empty() {
        return String::new();
    }
    if let Some(heading) = comment.strip_prefix("# ") {
        return format!("<p><strong>{heading}</strong></p>");
    }
    format!("<p>{}</p>", linked(comment))
}

fn linked(comment: &str) -> String {
    let mut plain = String::new();
    let mut rest = comment;
    while let Some((before, after)) = rest.split_once("[`") {
        plain += before;
        plain.push('`');
        let (words, after) = after.split_once(']').unwrap_or((after, ""));
        plain += words;
        rest = after
            .strip_prefix('(')
            .and_then(|link| link.split_once(')'))
            .map_or(after, |(_, after)| after);
    }
    plain += rest;
    readme::words(&plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = "\
impl<'b> Ui<'_, 'b> {
    /// Adds a button. Ask whether it was [`clicked`](Response::clicked).
    pub fn button(&mut self, label: impl AsRef<str>) -> Response<'_, 'b> {
        let hidden = 1;
    }

    /**
        Takes `two`
        lines.

        ```no_run
        # hidden();
            ui.list(2);
        ```
    */
    pub fn list(
        &mut self,
        count: usize,
        mut row: impl FnMut(&mut Ui, usize),
    ) -> Container<'_, 'b> {
    }

    fn private(&self) {}

    /// Ready early.
    pub const fn early(self) -> Self {}

    #[cfg(target_os = \"android\")]
    pub fn android(self) {}
}

pub fn free() {}

pub struct Theme {
    /// Behind everything.
    pub background: Color,
    controls: Vec<u8>,
}
";

    fn found() -> Vec<(String, String, String)> {
        let mut entries = Vec::new();
        read_file(SOURCE, "x.rs", &mut entries);
        entries
            .into_iter()
            .map(|entry| (entry.owner, entry.call, entry.about))
            .collect()
    }

    #[test]
    fn public_things_are_found_with_their_comments() {
        let expected = [
            (
                "Ui",
                "button(label)",
                "<p>Adds a button. Ask whether it was <code>clicked</code>.</p>",
            ),
            (
                "Ui",
                "list(count, row)",
                "<p>Takes <code>two</code> lines.</p><div class=\"code\"><pre class=\"listing\" \
                 tabindex=\"0\" role=\"group\" aria-label=\"Example\" data-panel><code>\
                 <span class=\"line\">ui.<span class=\"call\">list</span>(<span class=\"number\">2\
                 </span>);\n</span></code></pre></div>",
            ),
            ("Ui", "early()", "<p>Ready early.</p>"),
            ("Theme", "background", "<p>Behind everything.</p>"),
        ];
        let expected = expected.map(|(a, b, c)| (a.to_owned(), b.to_owned(), c.to_owned()));
        assert_eq!(found(), expected);
    }
}
