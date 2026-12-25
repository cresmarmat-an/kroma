//! The pages, and what is the same around all of them.

use std::fs;
use std::path::Path;

use crate::Result;

const ADDRESS: &str = "https://cresmarmat-an.github.io/kroma/";
const REPOSITORY: &str = "https://github.com/cresmarmat-an/kroma";
const MENU: [(&str, &str); 5] = [
    ("start.html", "Get started"),
    ("tutorials.html", "Tutorials"),
    ("examples.html", "Examples"),
    ("reference.html", "Reference"),
    ("status.html", "Status"),
];
const FIRST: &str = "index.html";
/// Shown for addresses that don't exist, at any depth, so its links need the full address.
const NOT_FOUND: &str = "404.html";

/// A page as it was written: a few settings, an empty line, and its content.
pub struct Page {
    pub file: String,
    pub body: String,
    title: String,
    description: String,
    /// The menu entry it belongs to.
    menu: String,
    /// Whether it gets a list of its parts at the side.
    has_parts: bool,
}

/// Every page in a folder.
pub fn read_all(folder: &Path) -> Result<Vec<Page>> {
    let mut files = fs::read_dir(folder)?.collect::<std::io::Result<Vec<_>>>()?;
    files.sort_by_key(|file| file.path());
    files
        .iter()
        .map(|file| {
            let name = file.file_name().to_string_lossy().into_owned();
            let text = fs::read_to_string(file.path())?.replace("\r\n", "\n");
            read(&name, &text).map_err(|error| format!("{name}: {error}").into())
        })
        .collect()
}

fn read(file: &str, text: &str) -> Result<Page> {
    let (settings, body) = text
        .split_once("\n\n")
        .ok_or("nothing after the settings")?;
    let setting = |wanted: &str| {
        settings
            .lines()
            .filter_map(|line| line.split_once(": "))
            .find(|(name, _)| *name == wanted)
            .map(|(_, value)| value.to_owned())
    };
    Ok(Page {
        file: file.to_owned(),
        body: body.to_owned(),
        title: setting("title").ok_or("no title")?,
        description: setting("description").ok_or("no description")?,
        menu: setting("menu").unwrap_or_else(|| file.to_owned()),
        has_parts: setting("parts").is_some_and(|value| value == "yes"),
    })
}

impl Page {
    /// The finished page around a body whose tags are filled in.
    pub fn html(&self, body: &str) -> Result<String> {
        let Self {
            title, description, ..
        } = self;
        let base = if self.file == NOT_FOUND {
            format!(r#"<base href="{ADDRESS}">"#)
        } else {
            String::new()
        };
        let icons = icons();
        let address = self.file.trim_end_matches(FIRST);
        let menu: String = MENU
            .iter()
            .map(|(file, name)| {
                let here = if *file == self.menu {
                    r#" aria-current="page""#
                } else {
                    ""
                };
                format!(r#"<li><a href="{file}"{here}>{name}</a></li>"#)
            })
            .collect();
        // The first page has the name in large letters right below.
        let name = if self.file == FIRST {
            ""
        } else {
            r#"<a class="name" href="index.html" data-on>Kroma</a>"#
        };
        let main = if self.has_parts {
            format!(
                r#"<main id="content" class="sheet guide" data-panel>{}<article>{body}</article></main>"#,
                parts(body)?
            )
        } else {
            let class = if self.file == FIRST { "home" } else { "wall" };
            format!(r#"<main id="content" class="{class}">{body}</main>"#)
        };
        Ok(format!(
            r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
{base}<title>{title}</title>
<meta name="description" content="{description}">
<link rel="canonical" href="{ADDRESS}{address}">
<meta property="og:title" content="{title}">
<meta property="og:description" content="{description}">
<meta property="og:image" content="{ADDRESS}pictures/preview.png">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta property="og:image:alt" content="Kroma">
<meta name="twitter:card" content="summary_large_image">
{icons}
<link rel="preload" href="albert.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="style.css">
<script src="site.js"></script>
<script src="live.js" defer></script>
</head>
<body>
<a class="skip" href="#content">Skip to the content</a>
<header class="top">
{name}
<nav aria-label="Pages" data-on><ul>{menu}<li><a href="{REPOSITORY}">GitHub</a></li></ul></nav>
</header>
{main}
<footer>
<p>Kroma drew every picture of a window on this site, from the code in <a href="{REPOSITORY}">its repository</a>.</p>
<p>Free to use under the <a href="{REPOSITORY}/blob/main/LICENSE">MIT license</a>. The photos have <a href="{REPOSITORY}/blob/main/crates/kroma/examples/leadline/photos/CREDITS.md">licenses of their own</a>. Made by <a href="https://github.com/cresmarmat-an">Cresmar Mat-an</a>.</p>
</footer>
</body>
</html>
"##
        ))
    }
}

/**
    The O of the name for the tab, in deep colors for light tabs and in bright ones for dark tabs.
    Some browsers take the last one whatever the tab looks like, and the deep colors show on both.
*/
fn icons() -> String {
    let mut links = String::new();
    for theme in ["dark", "light"] {
        for side in [16, 32, 48] {
            links += &format!(
                "<link rel=\"icon\" type=\"image/png\" sizes=\"{side}x{side}\" media=\"(prefers-color-scheme: {theme})\" href=\"pictures/icon-{theme}-{side}.png\">\n"
            );
        }
    }
    links + r#"<link rel="apple-touch-icon" href="pictures/icon-phone.png">"#
}

/// Links to every part that a page has, taken from its `<h2 id="...">` titles.
fn parts(body: &str) -> Result<String> {
    let links = body
        .split(r#"<h2 id=""#)
        .skip(1)
        .map(|part| {
            let (id, rest) = part.split_once("\">")?;
            let (title, _) = rest.split_once("</h2>")?;
            Some(format!(r##"<li><a href="#{id}">{title}</a></li>"##))
        })
        .collect::<Option<String>>()
        .ok_or("a title never ends")?;
    Ok(format!(
        r#"<nav class="parts" aria-label="On this page"><ol>{links}</ol></nav>"#
    ))
}
