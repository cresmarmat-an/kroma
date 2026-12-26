use std::fs;

use kroma::{Length, Ui};

const FILE: &str = "notes.txt";

struct Notes {
    text: String,
    /// What is in the file.
    saved: String,
    counts_words: bool,
    /// What went wrong, if anything did.
    trouble: Option<String>,
}

impl Notes {
    fn new(text: String) -> Self {
        Self {
            saved: text.clone(),
            text,
            counts_words: true,
            trouble: None,
        }
    }

    fn view(&mut self, ui: &mut Ui) {
        self.menus(ui);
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
                    ui.close_window();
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
