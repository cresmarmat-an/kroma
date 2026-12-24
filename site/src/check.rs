//! Looks through the finished site for what a reader would stumble over.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use crate::Result;

/// Fails with a list of every dead link, missing file, doubled id and undescribed picture.
pub fn whole_site(folder: &Path) -> Result {
    let mut pages = BTreeMap::new();
    for file in fs::read_dir(folder)? {
        let file = file?;
        let name = file.file_name().to_string_lossy().into_owned();
        if name.ends_with(".html") {
            pages.insert(name, fs::read_to_string(file.path())?);
        }
    }
    let mut wrong = Vec::new();
    for (name, html) in &pages {
        let ids: Vec<_> = values(html, " id=\"").collect();
        if ids.iter().collect::<BTreeSet<_>>().len() < ids.len() {
            wrong.push(format!("{name}: an id is there twice"));
        }
        if html.contains(" alt=\"\"") {
            wrong.push(format!("{name}: a picture has no description"));
        }
        let addresses = [" href=\"", " src=\"", " srcset=\""]
            .into_iter()
            .flat_map(|attribute| values(html, attribute))
            .flat_map(|value| value.split(", "))
            .filter_map(|one| one.split(' ').next());
        for address in addresses.filter(|address| !is_elsewhere(address)) {
            let (file, id) = address.split_once('#').unwrap_or((address, ""));
            let file = if file.is_empty() { name } else { file };
            let there = pages
                .get(file)
                .map(|html| id.is_empty() || html.contains(&format!(" id=\"{id}\"")));
            if !there.unwrap_or_else(|| folder.join(file).exists()) {
                wrong.push(format!("{name}: {address} doesn't exist"));
            }
        }
    }
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(wrong.join("\n").into())
    }
}

fn is_elsewhere(address: &str) -> bool {
    address.starts_with("https://") || address.starts_with("data:")
}

/// What stands between the quotes after every `attribute`.
fn values<'a>(html: &'a str, attribute: &'a str) -> impl Iterator<Item = &'a str> {
    html.split(attribute)
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
}
