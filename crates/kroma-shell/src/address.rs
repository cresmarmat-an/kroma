//! Opens addresses in the browser or the mail program.

use std::io;
use std::process::{Command, Stdio};

/// Only these may be opened. Anything else could start a program.
const KINDS: [&str; 3] = ["https://", "http://", "mailto:"];

/// Hands an address to the system.
pub(crate) fn open(address: &str) -> io::Result<()> {
    let is_known = KINDS.iter().any(|kind| {
        let start = address.get(..kind.len());
        start.is_some_and(|start| start.eq_ignore_ascii_case(kind))
    });
    if !is_known || address.contains(char::is_control) {
        let cause = "only https, http and mailto addresses can be opened";
        return Err(io::Error::new(io::ErrorKind::InvalidInput, cause));
    }
    let Some(mut opener) = opener() else {
        return Err(io::ErrorKind::Unsupported.into());
    };
    // Nobody waits for the browser, so it is left alone once it has started.
    opener
        .arg(address)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(drop)
}

/// The program of the system that opens addresses.
fn opener() -> Option<Command> {
    if cfg!(target_os = "windows") {
        let mut opener = Command::new("rundll32");
        opener.arg("url.dll,FileProtocolHandler");
        Some(opener)
    } else if cfg!(target_os = "macos") {
        Some(Command::new("open"))
    } else if cfg!(any(target_os = "android", target_os = "ios")) {
        None
    } else {
        Some(Command::new("xdg-open"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_and_files_are_not_opened() {
        let refused = [
            "",
            "calc.exe",
            "file:///etc/passwd",
            "javascript:1",
            "https:/x",
            "ht\u{e9}",
        ];
        for address in refused {
            let error = open(address).expect_err(address);
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput, "{address}");
        }
        assert!(open("https://example.com\n--help").is_err());
    }
}
