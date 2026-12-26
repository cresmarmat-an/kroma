//! Uses the seedbook example the way somebody in a seed library would.

#[path = "../examples/seedbook/book.rs"]
mod book;
#[path = "../examples/seedbook/desk.rs"]
mod desk;
#[path = "../examples/seedbook/packet.rs"]
mod packet;

use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{env, fs};

use book::Book;
use desk::Desk;
use kroma::testing::{Event, Key, TestError, Tester};

fn desk(file: Option<&Path>) -> Tester {
    let mut desk = Desk::open(file.map(Path::to_owned));
    Tester::new(move |ui| desk.show(ui))
        .theme(desk::theme(false))
        .window(1080.0, 700.0, 1.0)
}

/// A file in the system's folder for such things, which goes away again.
struct Scrap(PathBuf);

impl Scrap {
    fn new(name: &str) -> Self {
        let name = format!("kroma-{}-{name}", std::process::id());
        Self(env::temp_dir().join(name))
    }
}

impl Drop for Scrap {
    fn drop(&mut self) {
        fs::remove_file(&self.0).ok();
    }
}

#[test]
fn seeds_are_found_changed_and_kept() -> Result<(), TestError> {
    let file = Scrap::new("kept.txt");
    let first = book::Book::sample().packets[2].line();
    fs::write(&file.0, first + "\n").expect("the file can be written");
    let mut app = desk(Some(&file.0));

    app.click("Search")?;
    app.type_text("cherokee");
    app.click("Cherokee Purple tomato")?;
    app.click("Kind")?;
    app.click("Herb")?;
    app.click("Shade")?;
    app.click("Notes")?;
    app.key(Key::End);
    app.key(Key::Enter);
    app.type_text("Not really a herb.\\n");
    app.shortcut("Ctrl+S");

    let kept = Book::open(&file.0).expect("it can be read again");
    let packet = &kept.packets[0];
    assert_eq!(
        (packet.kind, packet.light),
        (packet::Kind::Herb, packet::Light::Shade)
    );
    assert!(
        packet.notes.ends_with("\nNot really a herb.\\n"),
        "{:?}",
        packet.notes
    );
    Ok(())
}

#[test]
fn the_window_asks_before_changes_get_lost() -> Result<(), TestError> {
    let mut app = desk(None);
    app.shortcut("Ctrl+N");
    app.wait(Duration::from_secs(1));
    let table = app.area("All the seeds")?;
    let row = app.area("New seeds")?;
    assert!(row.bottom() <= table.bottom(), "the new row shows");
    assert!(app.asks().title.is_some_and(|title| title.contains('*')));
    app.send(&[Event::CloseAsked]);
    assert!(!app.asks().close);
    app.click("Stay")?;
    app.send(&[Event::CloseAsked]);
    app.click("Close without saving")?;
    assert!(app.asks().close);
    Ok(())
}

#[test]
fn deleting_asks_first_and_takes_the_right_one() -> Result<(), TestError> {
    let mut app = desk(None);
    app.click("Name")?;
    app.right_click("Black Beauty courgette")?;
    app.click("Delete...")?;
    app.click("Delete")?;
    app.wait(Duration::from_secs(1));
    assert!(!app.has("Black Beauty courgette"));
    assert!(app.has("21 kinds, 354 bags"));
    Ok(())
}

#[test]
fn a_broken_file_is_named_and_changes_nothing() -> Result<(), TestError> {
    let file = Scrap::new("broken.txt");
    fs::write(&file.0, "Leek\tVegetable\n").expect("the file can be written");
    let mut app = desk(None);
    app.send(&[Event::Dropped(file.0.clone())]);
    let news = format!(
        "{} can't be opened: line 1: it has 2 columns instead of 8",
        file.0.display()
    );
    assert!(app.has(&news));
    assert!(app.has("22 kinds, 368 bags"));
    Ok(())
}
