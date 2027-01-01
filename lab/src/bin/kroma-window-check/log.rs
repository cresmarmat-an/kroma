//! Keeps what Kroma says about the graphics of this computer, also if the check ends badly.

use std::env;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::{self, Command, ExitCode};

/// Tells the second run where its words go.
const PLACE: &str = "KROMA_WINDOW_CHECK_LOG";
/// Makes Kroma say what it draws with.
const SPEAK: &str = "KROMA_LOG";
/// What is left beside the program if the check ended badly.
const TROUBLE: &str = "kroma-window-check-trouble.txt";
/// The lines that matter all start like this.
const START: &str = "kroma: ";

pub struct Log(PathBuf);

impl Log {
    /// The log of this run, if it is the second one.
    pub fn of_this_run() -> Option<Self> {
        env::var_os(PLACE).map(|place| Self(place.into()))
    }

    /// What was said about windows and drivers, each thing once.
    pub fn about_drawing(&self) -> Vec<String> {
        let words = fs::read_to_string(&self.0).unwrap_or_default();
        let mut lines: Vec<String> = Vec::new();
        for line in words.lines().filter_map(|line| line.strip_prefix(START)) {
            let is_new = !lines.iter().any(|known| known == line);
            if is_new && !line.starts_with("a frame") {
                lines.push(line.to_owned());
            }
        }
        lines
    }
}

/// Runs the program again with its words going to a file.
pub fn run_with_log() -> ExitCode {
    let place = env::temp_dir().join(format!("kroma-window-check-{}.txt", process::id()));
    let went_well = match run(&place) {
        Ok(went_well) => went_well,
        Err(error) => {
            leave_trouble(&format!("The check could not start: {error}\n"));
            return ExitCode::FAILURE;
        }
    };
    if !went_well {
        leave_trouble(&fs::read_to_string(&place).unwrap_or_default());
    }
    // A file that stays in the folder for such files does no harm.
    let _ = fs::remove_file(&place);
    if went_well {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn run(place: &Path) -> io::Result<bool> {
    let program = env::current_exe()?;
    let ended = Command::new(program)
        .env(PLACE, place)
        .env(SPEAK, "1")
        .stderr(File::create(place)?)
        .status()?;
    Ok(ended.success())
}

/// Puts a file beside the program that says what went wrong.
fn leave_trouble(words: &str) {
    let beside = env::current_exe().ok();
    let folder = beside.as_deref().and_then(Path::parent);
    let file = folder.unwrap_or(Path::new(".")).join(TROUBLE);
    if let Err(error) = fs::write(&file, words) {
        eprintln!("{words}\n{} could not be written: {error}", file.display());
    }
}
