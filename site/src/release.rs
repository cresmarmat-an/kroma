//! Which version of Kroma is out, so that the site never offers one that isn't.

use std::path::Path;
use std::process::Command;

use crate::Result;

const REPOSITORY: &str = "https://github.com/cresmarmat-an/kroma";

/// The tag of the newest version, such as `v0.1.0`, or nothing before the first one.
pub fn newest(site: &Path) -> Result<Option<String>> {
    let git = Command::new("git")
        .current_dir(site)
        .args(["tag", "--list", "v*", "--sort=-version:refname"])
        .output()?;
    if !git.status.success() {
        return Err(String::from_utf8_lossy(&git.stderr).into());
    }
    let tags = String::from_utf8(git.stdout)?;
    Ok(tags.lines().next().map(str::to_owned))
}

/// The command that adds Kroma to a project.
pub fn install(newest: Option<&str>) -> String {
    let version = newest.map(|tag| format!(" --tag {tag}"));
    format!(
        "cargo add kroma --git {REPOSITORY}{}",
        version.unwrap_or_default()
    )
}

/**
    The changelog as HTML, without its own title and with an id for every version. Versions after
    the newest one say that they aren't out yet.
*/
pub fn changelog(text: &str, newest: Option<&str>) -> Result<String> {
    let (_, versions) = text.split_once("\n## ").ok_or("the changelog is empty")?;
    let versions: Vec<_> = versions.split("\n## ").collect();
    let coming = match newest {
        Some(tag) => versions
            .iter()
            .position(|version| format!("v{}", number(version)) == tag)
            .ok_or_else(|| format!("the changelog doesn't have {tag}"))?,
        None => versions.len(),
    };
    let sections = versions.iter().enumerate().map(|(index, version)| {
        let number = number(version);
        let content = version.split_once('\n').map_or("", |(_, content)| content);
        let note = if index < coming {
            "<p><strong>Not out yet.</strong> This is what the next version will have.</p>\n"
        } else {
            ""
        };
        let content = crate::readme::blocks(content);
        format!("<h2 id=\"v{number}\">{number}</h2>\n{note}{content}")
    });
    Ok(sections.collect())
}

/// The `0.1.0` that a version's part of the changelog starts with.
fn number(version: &str) -> &str {
    version.split_whitespace().next().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "# Changelog\n\nWords.\n\n## 0.2.0\n\n- b\n\n## 0.1.0\n\n- a\n";

    #[test]
    fn the_command_names_a_version_only_once_it_is_out() {
        assert!(install(None).ends_with("/kroma"));
        assert!(install(Some("v0.1.0")).ends_with("/kroma --tag v0.1.0"));
    }

    #[test]
    fn versions_after_the_newest_are_not_out_yet() {
        let notes = |newest| {
            changelog(TEXT, newest)
                .unwrap()
                .matches("Not out yet")
                .count()
        };
        assert_eq!(notes(None), 2);
        assert_eq!(notes(Some("v0.1.0")), 1);
        assert_eq!(notes(Some("v0.2.0")), 0);
    }

    #[test]
    fn a_version_has_to_be_in_the_changelog() {
        assert!(changelog(TEXT, Some("v0.3.0")).is_err());
        assert!(changelog("# Changelog\n", None).is_err());
    }
}
