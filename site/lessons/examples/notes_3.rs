use std::fs;

use kroma::{Length, Ui};

const FILE: &str = "notes.txt";

struct Notes {
    text: String,
    /// What is in the file.
    saved: String,
    counts_words: bool,
    /// Whether the question before closing is open.
    is_asking: bool,
    /// What went wrong, if anything did.
    trouble: Option<String>,
}

impl Notes {
    fn new(text: String) -> Self {
        Self {
            saved: text.clone(),
            text,
            counts_words: true,
            is_asking: false,
            trouble: None,
        }
    }

    fn view(&mut self, ui: &mut Ui) {
        self.menus(ui);
        if ui.close_asked() {
            self.close(ui);
        }
        self.question(ui);
        ui.text_area("Notes", &mut self.text)
            .hint("What do you want to remember?")
            .width(Length::Fill(1.0))
            .height(Length::Fill(1.0));
        if let Some(trouble) = &self.trouble {
            ui.text(trouble);
        }
        if self.counts_words {
            let words = self.text.split_whitespace().count();
            ui.quiet_text(format!("Words: {words}"));
        }
    }

    fn menus(&mut self, ui: &mut Ui) {
        let mut save = ui.shortcut("Ctrl+S");
        ui.menu_bar(|ui| {
            ui.menu("File", |ui| {
                save |= ui
                    .item("Save")
                    .keys("Ctrl+S")
                    .disabled(!self.is_changed())
                    .clicked();
                ui.separator();
                if ui.item("Close").clicked() {
                    self.close(ui);
                }
            });
            ui.menu("View", |ui| {
                ui.check_item("Count words", &mut self.counts_words);
            });
        });
        if save {
            self.save();
        }
    }

    /// Closes the window, unless something would get lost.
    fn close(&mut self, ui: &mut Ui) {
        if self.is_changed() {
            self.is_asking = true;
        } else {
            ui.close_window();
        }
    }

    fn question(&mut self, ui: &mut Ui) {
        let mut is_open = self.is_asking;
        ui.dialog("Save your notes?", &mut is_open, |ui| {
            ui.text("What you wrote since the last time is not in the file yet.");
            ui.row(|ui| {
                if ui.button("Throw away").clicked() {
                    ui.close_window();
                }
                if ui.main_button("Save").clicked() {
                    self.save();
                    self.is_asking = false;
                    if self.trouble.is_none() {
                        ui.close_window();
                    }
                }
            });
        });
        self.is_asking &= is_open;
    }

    fn is_changed(&self) -> bool {
        self.text != self.saved
    }

    fn save(&mut self) {
        match fs::write(FILE, &self.text) {
            Ok(()) => {
                self.saved = self.text.clone();
                self.trouble = None;
            }
            Err(error) => {
                self.trouble = Some(format!("Not saved: {error}"));
            }
        }
    }
}

fn main() -> kroma::Result {
    // There is no file yet when the app starts for the first time.
    let text = fs::read_to_string(FILE).unwrap_or_default();
    let mut notes = Notes::new(text);
    kroma::app("Notes")
        .size(420.0, 320.0)
        .run(move |ui| notes.view(ui))
}

#[cfg(test)]
mod tests {
    use kroma::testing::{Event, TestError, Tester};

    use super::*;

    fn opened() -> Tester {
        let mut notes = Notes::new(String::from("Milk"));
        Tester::new(move |ui| notes.view(ui))
    }

    #[test]
    fn it_closes_at_once_when_nothing_is_new() {
        let mut test = opened();
        test.send(&[Event::CloseAsked]);
        assert!(test.asks().close);
    }

    #[test]
    fn it_asks_before_new_words_get_lost() -> Result<(), TestError> {
        let mut test = opened();
        test.click("Notes")?;
        test.type_text("Eggs");
        test.send(&[Event::CloseAsked]);
        assert!(!test.asks().close);
        test.click("Throw away")?;
        assert!(test.asks().close);
        Ok(())
    }
}
