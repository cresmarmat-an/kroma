//! Builds Kroma's website into a folder.
//!
//! The code on the pages comes from programs that compile, and their pictures from running them.

mod check;
mod highlight;
mod page;
mod pictures;
mod readme;
mod reference;
mod source;
mod tags;
mod tokens;

use std::fs;
use std::path::{Path, PathBuf};

/// What goes wrong here is for a person to read, so its text is enough.
type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() -> Result {
    let site = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = match std::env::args_os().nth(1) {
        Some(folder) => PathBuf::from(folder),
        None => site.join("out"),
    };
    if out.exists() {
        fs::remove_dir_all(&out)?;
    }
    let pictures = out.join("pictures");
    fs::create_dir_all(&pictures)?;
    pictures::take(site, &pictures)?;
    pictures::copy_titles(site, &pictures)?;

    for file in fs::read_dir(site.join("static"))? {
        let file = file?;
        fs::copy(file.path(), out.join(file.file_name()))?;
    }
    let style = fs::read_to_string(site.join("static/style.css"))?;
    fs::write(out.join("style.css"), tokens::css() + &style)?;

    let tags = tags::Tags::new(site, &pictures)?;
    let pages = page::read_all(&site.join("pages"))?;
    for page in &pages {
        let body = tags.fill(&page.body)?;
        fs::write(out.join(&page.file), page.html(&body)?)?;
    }
    check::whole_site(&out)?;
    println!("{} pages in {}", pages.len(), out.display());
    Ok(())
}
