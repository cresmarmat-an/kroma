//! Builds the part of Kroma that runs on the pages.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::{Result, pictures};

const TARGET: &str = "wasm32-unknown-unknown";
const FILE: &str = "live.wasm";

/// Builds `site/live` for browsers, and puts it beside the pages.
pub fn build(site: &Path, out: &Path) -> Result {
    let target = pictures::target_folder(site);
    let built = Command::new(env!("CARGO"))
        .args(["build", "--release", "--package", "kroma-live", "--target"])
        .arg(TARGET)
        .arg("--target-dir")
        .arg(&target)
        .current_dir(site)
        .status()?;
    if !built.success() {
        return Err(
            format!("no module for browsers. `rustup target add {TARGET}` may help").into(),
        );
    }
    let module = target.join(TARGET).join("release/kroma_live.wasm");
    fs::copy(module, out.join(FILE))?;
    Ok(())
}
