//! Fills in the tags on a page, such as `{{code counter}}`.

use std::path::{Path, PathBuf};

use crate::Result;
use crate::highlight::{escape, rust};
use crate::reference::{Kind, Reference};
use crate::{pictures, readme, release, source};

const OPEN: &str = "{{";
const CLOSE: &str = "}}";

/// What the tags take their content from.
pub struct Tags {
    site: PathBuf,
    pictures: PathBuf,
    reference: Reference,
    /// The tag of the newest version of Kroma.
    newest: Option<String>,
}

impl Tags {
    pub fn new(site: &Path, pictures: &Path) -> Result<Self> {
        Ok(Self {
            site: site.to_owned(),
            pictures: pictures.to_owned(),
            reference: Reference::read(site)?,
            newest: release::newest(site)?,
        })
    }

    /// Replaces every tag in a page.
    pub fn fill(&self, page: &str) -> Result<String> {
        let mut html = String::new();
        let mut rest = page;
        while let Some((before, after)) = rest.split_once(OPEN) {
            let (tag, after) = after.split_once(CLOSE).ok_or("a tag never ends")?;
            html += before;
            html += &self
                .one(tag)
                .map_err(|error| format!("{{{{{tag}}}}}: {error}"))?;
            rest = after;
        }
        Ok(html + rest)
    }

    fn one(&self, tag: &str) -> Result<String> {
        let (words, about) = tag.split_once('|').unwrap_or((tag, ""));
        let about = about.trim();
        match words.split_whitespace().collect::<Vec<_>>()[..] {
            ["code", name] => self.program(name, None),
            ["code", name, "since", earlier] => self.program(name, Some(earlier)),
            ["part", name] => self.parts(name, about),
            ["sample", name] => self.sample(name, about),
            ["lines", name] => self.lines(name, about),
            ["picture", name] => pictures::html(&self.pictures, name, about, false),
            ["first-picture", name] => pictures::html(&self.pictures, name, about, true),
            ["counter"] => self.counter(),
            ["methods", owner] => self.reference.html(owner, Kind::Method),
            ["fields", owner] => self.reference.html(owner, Kind::Field),
            ["install"] => Ok(release::install(self.newest.as_deref())),
            ["changelog"] => {
                let text = std::fs::read_to_string(self.site.join("../CHANGELOG.md"))?;
                release::changelog(&text, self.newest.as_deref())
            }
            ["readme"] => readme::part(&self.site, about),
            _ => Err("no such tag".into()),
        }
    }

    /// A whole program. Lines that an earlier one doesn't have stand out.
    fn program(&self, name: &str, earlier: Option<&str>) -> Result<String> {
        let text = source::read(&self.site, name)?;
        let text = source::without_tests(&text);
        let marks = match earlier {
            Some(earlier) => source::new_lines(&source::read(&self.site, earlier)?, text),
            None => vec![false; text.lines().count()],
        };
        Ok(code(name, text, &marks))
    }

    /// Items of a program, separated by semicolons.
    fn parts(&self, name: &str, wanted: &str) -> Result<String> {
        let text = source::read(&self.site, name)?;
        let mut all = String::new();
        let mut after_const = false;
        for wanted in wanted.split(';').map(str::trim) {
            let item = source::item(&text, wanted)?;
            let is_const = wanted.starts_with("const ");
            if !all.is_empty() {
                all += if after_const && is_const {
                    "\n"
                } else {
                    "\n\n"
                };
            }
            all += &item;
            after_const = is_const;
        }
        Ok(code(name, &all, &vec![false; all.lines().count()]))
    }

    /// The lines from one that has the first words to one that has the last, as in `if ... }`.
    fn lines(&self, name: &str, ends: &str) -> Result<String> {
        let lines = self.stretch(name, ends)?;
        Ok(code(name, &lines, &vec![false; lines.lines().count()]))
    }

    /// Such lines as a decoration, with nothing to read or copy.
    fn sample(&self, name: &str, ends: &str) -> Result<String> {
        let lines = rust(&self.stretch(name, ends)?);
        Ok(format!(
            r#"<code class="sample" aria-hidden="true">{lines}</code>"#
        ))
    }

    fn stretch(&self, name: &str, ends: &str) -> Result<String> {
        let text = source::read(&self.site, name)?;
        let (first, last) = ends.split_once(" ... ").ok_or("no ` ... ` in it")?;
        source::stretch(&text, first, last)
    }

    /// The counter's pictures, with real buttons over the ones that Kroma drew.
    fn counter(&self) -> Result<String> {
        let about = "A window with the words Count: 0 and a button called Add one";
        let picture = pictures::html(&self.pictures, "counter-0", about, false)?;
        let places = std::fs::read_to_string(self.pictures.join("counter-0-light.places"))?;
        let mut place = places.split_whitespace();
        let mut next = || place.next().ok_or("the counter has no button");
        let (left, top, width, height) = (next()?, next()?, next()?, next()?);
        Ok(format!(
            r#"<div class="window counter">{picture}<button type="button" hidden style="left:{left}%;top:{top}%;width:{width}%;height:{height}%">Add one</button></div>"#
        ))
    }
}

/// Code with colors, and a file name for screen readers.
fn code(name: &str, text: &str, new: &[bool]) -> String {
    let lines: String = text
        .lines()
        .zip(new)
        .map(|(line, new)| {
            let kind = if *new { "ins" } else { "span" };
            format!("<{kind} class=\"line\">{}\n</{kind}>", rust(line))
        })
        .collect();
    let name = escape(name);
    format!(
        r#"<div class="code"><pre class="listing" tabindex="0" role="group" aria-label="{name}.rs" data-panel><code>{lines}</code></pre><span class="file">src/main.rs</span></div>"#
    )
}
