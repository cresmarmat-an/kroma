//! All the seeds of the library, and the file they are kept in.

use std::path::{Path, PathBuf};
use std::{fs, io};

use crate::packet::{Kind, MONTHS, Packet};

const SAMPLE: &str = include_str!("seeds.txt");
/// Where a book without a file of its own is saved.
const DEFAULT_FILE: &str = "seeds.txt";

pub struct Book {
    pub packets: Vec<Packet>,
    file: PathBuf,
    /// What the file says, to notice changes.
    saved: Vec<Packet>,
}

impl Book {
    /// The book that comes with the example.
    pub fn sample() -> Self {
        let packets = read(SAMPLE).expect("the sample is checked by a test");
        Self {
            saved: packets.clone(),
            packets,
            file: DEFAULT_FILE.into(),
        }
    }

    pub fn open(file: &Path) -> Result<Self, String> {
        let text = fs::read_to_string(file).map_err(|error| error.to_string())?;
        let packets = read(&text)?;
        Ok(Self {
            saved: packets.clone(),
            packets,
            file: file.to_owned(),
        })
    }

    pub fn save(&mut self) -> io::Result<()> {
        let lines: Vec<String> = self.packets.iter().map(Packet::line).collect();
        fs::write(&self.file, lines.join("\n") + "\n")?;
        self.saved.clone_from(&self.packets);
        Ok(())
    }

    pub fn is_changed(&self) -> bool {
        self.packets != self.saved
    }

    pub fn file_name(&self) -> String {
        let name = self.file.file_name().unwrap_or(self.file.as_os_str());
        name.to_string_lossy().into_owned()
    }

    /// The places of what fits a search, in the order it was written down.
    pub fn find(&self, words: &str, kind: Option<Kind>) -> Vec<usize> {
        let words = words.trim().to_lowercase();
        let fits = |packet: &Packet| {
            let is_kind = kind.is_none_or(|kind| packet.kind == kind);
            is_kind
                && (packet.name.to_lowercase().contains(&words)
                    || packet.notes.to_lowercase().contains(&words)
                    || MONTHS[packet.sow].to_lowercase().starts_with(&words))
        };
        let places = self.packets.iter().enumerate();
        places
            .filter(|(_, packet)| fits(packet))
            .map(|(place, _)| place)
            .collect()
    }
}

fn read(text: &str) -> Result<Vec<Packet>, String> {
    let lines = text.lines().enumerate();
    lines
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(number, line)| {
            Packet::read(line).map_err(|error| format!("line {}: {error}", number + 1))
        })
        .collect()
}
