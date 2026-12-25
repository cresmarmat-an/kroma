//! Takes parts of Kroma's README and guides, so the site never says something else than they do.

use std::fs;
use std::path::{Path, PathBuf};

use crate::Result;
use crate::highlight::escape;

const ONLINE: &str = "https://github.com/cresmarmat-an/kroma/blob/main/";

/// What stands under one `## Title`, as HTML. The README comes first, then the `docs` folder.
pub fn part(site: &Path, title: &str) -> Result<String> {
    let start = format!("\n## {title}\n");
    for file in texts(&site.join(".."))? {
        let text = fs::read_to_string(&file)?.replace("\r\n", "\n");
        if let Some((_, rest)) = text.split_once(&start) {
            return Ok(blocks(rest.split("\n## ").next().unwrap_or(rest)));
        }
    }
    Err(format!("neither the README nor a file in docs has a part called {title}").into())
}

fn texts(repository: &Path) -> Result<Vec<PathBuf>> {
    let mut files = vec![repository.join("README.md")];
    let docs = repository.join("docs");
    if docs.exists() {
        for file in fs::read_dir(docs)? {
            files.push(file?.path());
        }
        files.retain(|file| file.extension().is_some_and(|ending| ending == "md"));
        files[1..].sort();
    }
    Ok(files)
}

/// Paragraphs, lists, tables and `### titles` as HTML.
pub fn blocks(markdown: &str) -> String {
    let blocks = markdown
        .split("\n\n")
        .map(str::trim)
        .filter(|block| !block.is_empty());
    blocks
        .map(|block| {
            if block.starts_with('|') {
                table(block)
            } else if let Some(title) = block.strip_prefix("### ") {
                format!("<h3>{}</h3>\n", words(title))
            } else if let Some(list) = block.strip_prefix("- ") {
                let items: String = list
                    .split("\n- ")
                    .map(|item| format!("<li>{}</li>", words(item)))
                    .collect();
                format!("<ul>{items}</ul>\n")
            } else {
                format!("<p>{}</p>\n", words(block))
            }
        })
        .collect()
}

/// A table whose first column names its rows.
fn table(block: &str) -> String {
    let row = |line: &str, first: &str, rest: &str| -> String {
        let cells = line.trim_matches('|').split(" | ").enumerate();
        cells
            .map(|(index, cell)| {
                let tag = if index == 0 { first } else { rest };
                let close = tag.split(' ').next().unwrap_or(tag);
                format!("<{tag}>{}</{close}>", words(cell.trim()))
            })
            .collect()
    };
    let mut lines = block.lines();
    let column = r#"th scope="col""#;
    let head = row(lines.next().unwrap_or_default(), column, column);
    // The line below the head only has dashes.
    let body: String = lines
        .skip(1)
        .map(|line| format!("<tr>{}</tr>", row(line, r#"th scope="row""#, "td")))
        .collect();
    format!("<table><thead><tr>{head}</tr></thead><tbody>{body}</tbody></table>\n")
}

/// Words with `code`, **bold** and [links](address) in them, as HTML.
pub fn words(markdown: &str) -> String {
    let coded = between(&escape(markdown), "`", "code");
    links(&between(&coded, "**", "strong"))
}

fn between(text: &str, mark: &str, tag: &str) -> String {
    text.split(mark)
        .enumerate()
        .map(|(index, piece)| {
            if index % 2 == 1 {
                format!("<{tag}>{piece}</{tag}>")
            } else {
                piece.to_owned()
            }
        })
        .collect()
}

fn links(text: &str) -> String {
    let mut html = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("](") {
        let Some(((start, shown), (address, later))) =
            before.rsplit_once('[').zip(after.split_once(')'))
        else {
            break;
        };
        let place = if address.starts_with("https://") {
            ""
        } else {
            ONLINE
        };
        html += &format!(r#"{start}<a href="{place}{address}">{shown}</a>"#);
        rest = later;
    }
    html + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paragraphs_and_lists_become_html() {
        assert_eq!(
            blocks("\nSome `a < b`.\n\n### Title\n\n- **One:** first\n  line\n- two\n"),
            "<p>Some <code>a &lt; b</code>.</p>\n<h3>Title</h3>\n\
             <ul><li><strong>One:</strong> first\n  line</li><li>two</li></ul>\n"
        );
    }

    #[test]
    fn tables_name_their_rows() {
        assert_eq!(
            blocks("| A | B |\n| --- | --- |\n| c | d |"),
            "<table><thead><tr><th scope=\"col\">A</th><th scope=\"col\">B</th></tr></thead>\
             <tbody><tr><th scope=\"row\">c</th><td>d</td></tr></tbody></table>\n"
        );
    }

    #[test]
    fn links_lead_to_the_repository_unless_they_are_whole() {
        assert_eq!(
            words("[a](bench) and [b](https://b.c)"),
            "<a href=\"https://github.com/cresmarmat-an/kroma/blob/main/bench\">a</a> and \
             <a href=\"https://b.c\">b</a>"
        );
        assert_eq!(words("[a](never"), "[a](never");
    }
}
