//! Runs every program in the studio, and puts the pictures it takes on the pages.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::Result;

/// Builds and runs the programs. Each saves its pictures in `folder`.
pub fn take(site: &Path, folder: &Path) -> Result {
    let studio = site.join("studio");
    let target = target_folder(site);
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

/// Where Cargo puts what it builds.
pub fn target_folder(site: &Path) -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| site.join("target"), PathBuf::from)
}

/// How every PNG file starts.
const PNG: &[u8] = b"\x89PNG";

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
    let kind = |ending: &str| {
        let is_there = |kind: &&str| folder.join(format!("{name}{ending}@1x.{kind}")).exists();
        ["png", "jpg"].into_iter().find(is_there)
    };
    let (first, dark, kind) = if let Some(kind) = kind("-light") {
        let (light, dark) = (format!("{name}-light"), format!("{name}-dark"));
        (light, Some(dark), kind)
    } else if let Some(kind) = kind("") {
        (name.to_owned(), None, kind)
    } else {
        return Err(format!("no program took a picture called {name}").into());
    };
    let (width, height) = size(&folder.join(format!("{first}@1x.{kind}")))?;
    let files = |name: &str| {
        let twice = width * 2;
        format!("pictures/{name}@1x.{kind} {width}w, pictures/{name}@2x.{kind} {twice}w")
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
        r#"<picture>{dark}<img src="pictures/{first}@1x.{kind}" sizes="{sizes}" srcset="{}" width="{width}" height="{height}" alt="{description}" {loading} decoding="async"></picture>"#,
        files(&first)
    ))
}

/// The width and height that a PNG or JPEG file says it has.
fn size(file: &Path) -> Result<(u32, u32)> {
    let bytes = fs::read(file)?;
    let number = |at: usize, length: usize| -> Option<u32> {
        let bytes = bytes.get(at..at + length)?;
        Some(
            bytes
                .iter()
                .fold(0, |all, byte| all << 8 | u32::from(*byte)),
        )
    };
    let found = if bytes.starts_with(PNG) {
        number(16, 4).zip(number(20, 4))
    } else {
        // The section with the size begins with these bytes. Its height comes first.
        let start = bytes.windows(2).position(|two| two == [0xff, 0xc0]);
        start.and_then(|start| number(start + 7, 2).zip(number(start + 5, 2)))
    };
    found.ok_or_else(|| format!("{} is not a picture", file.display()).into())
}
