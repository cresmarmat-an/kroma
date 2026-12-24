//! Runs every program in the studio, and puts the pictures it takes on the pages.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::Result;

/// Builds and runs the programs. Each saves its pictures in `folder`.
pub fn take(site: &Path, folder: &Path) -> Result {
    let studio = site.join("studio");
    let target = PathBuf::from(
        std::env::var_os("CARGO_TARGET_DIR").unwrap_or_else(|| site.join("target").into()),
    );
    let built = Command::new(env!("CARGO"))
        .args(["build", "--examples", "--target-dir"])
        .arg(&target)
        .current_dir(&studio)
        .status()?;
    if !built.success() {
        return Err("a program on the site doesn't compile".into());
    }
    let manifest = fs::read_to_string(studio.join("Cargo.toml"))?;
    let running = programs(&manifest)
        .map(|name| {
            let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
            let program = target.join("debug/examples").join(file);
            Ok((
                name,
                Command::new(program)
                    .env("KROMA_PICTURES", folder)
                    .spawn()?,
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    for (name, mut program) in running {
        if !program.wait()?.success() {
            return Err(format!("the program {name} could not take its pictures").into());
        }
    }
    Ok(())
}

/// Kroma's name, the icons and the picture for links, which `examples/title.rs` draws.
const NAMES: [&str; 10] = [
    "title-light.png",
    "title-dark.png",
    "icon-light-16.png",
    "icon-light-32.png",
    "icon-light-48.png",
    "icon-dark-16.png",
    "icon-dark-32.png",
    "icon-dark-48.png",
    "icon-phone.png",
    "preview.png",
];

/// Copies the pictures of the name that the repository keeps.
pub fn copy_names(site: &Path, folder: &Path) -> Result {
    for name in NAMES {
        fs::copy(site.join("../assets").join(name), folder.join(name))?;
    }
    Ok(())
}

/// The name under each `[[example]]`.
fn programs(manifest: &str) -> impl Iterator<Item = &str> {
    let parts = manifest.split("[[example]]").skip(1);
    parts.filter_map(|part| part.split('"').nth(1))
}

/// The HTML of one picture, in light and dark if the program follows the system.
pub fn html(folder: &Path, name: &str, description: &str, hurry: bool) -> Result<String> {
    let has = |ending: &str| folder.join(format!("{name}{ending}@1x.png")).exists();
    let (first, dark) = if has("-light") {
        (format!("{name}-light"), Some(format!("{name}-dark")))
    } else if has("") {
        (name.to_owned(), None)
    } else {
        return Err(format!("no program took a picture called {name}").into());
    };
    let (width, height) = size(&folder.join(format!("{first}@1x.png")))?;
    let files = |name: &str| {
        let twice = width * 2;
        format!("pictures/{name}@1x.png {width}w, pictures/{name}@2x.png {twice}w")
    };
    // Without the room a picture gets, a phone would load the large one for nothing.
    let sizes = format!("(max-width: {width}px) 100vw, {width}px");
    let dark = dark.map_or(String::new(), |dark| {
        format!(
            r#"<source media="(prefers-color-scheme: dark)" sizes="{sizes}" srcset="{}">"#,
            files(&dark)
        )
    });
    let loading = if hurry {
        r#"fetchpriority="high""#
    } else {
        r#"loading="lazy""#
    };
    Ok(format!(
        r#"<picture>{dark}<img src="pictures/{first}@1x.png" sizes="{sizes}" srcset="{}" width="{width}" height="{height}" alt="{description}" {loading} decoding="async"></picture>"#,
        files(&first)
    ))
}

/// The width and height that a PNG file says it has, which are always at the same place.
fn size(file: &Path) -> Result<(u32, u32)> {
    let bytes = fs::read(file)?;
    let number = |at: usize| -> Option<u32> {
        let four = bytes.get(at..at + 4)?;
        Some(u32::from_be_bytes(four.try_into().ok()?))
    };
    number(16)
        .zip(number(20))
        .ok_or_else(|| format!("{} is not a picture", file.display()).into())
}
