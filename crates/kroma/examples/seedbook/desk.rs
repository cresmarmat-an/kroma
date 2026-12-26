//! The window: what is on it, and what its buttons, menus and keys do.

use std::path::{Path, PathBuf};

use kroma::{Column, Length, Part, Side, Sorted, Table, Theme, Ui, rgb};

use crate::book::Book;
use crate::packet::{Kind, Light, MONTHS, Packet};

const TITLE: &str = "Seedbook";
/// Fewer bags than this, and the drawer needs filling.
const FEW: u32 = 7;

pub fn theme(dark: bool) -> Theme {
    if dark {
        Theme::dark().accent(rgb(0xff8f6b))
    } else {
        Theme::light().accent(rgb(0xb23a1e))
    }
}

/// A question that has to be answered first.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Question {
    Delete,
    Close,
}

pub struct Desk {
    book: Book,
    words: String,
    /// The branch of the tree that was picked. Without one, everything shows.
    kind: Option<Kind>,
    table: Table,
    /// Which packets the table shows, by their places in the book.
    shown: Vec<usize>,
    /// The packet on the right, by its place in the book.
    picked: Option<usize>,
    /// The one that a menu or a question is about.
    question: Option<Question>,
    shows_about: bool,
    is_dark: bool,
    shows_kinds: bool,
    news: String,
}

impl Desk {
    pub fn open(file: Option<PathBuf>) -> Self {
        let mut desk = Self {
            book: Book::sample(),
            words: String::new(),
            kind: None,
            table: Table::new([
                Column::new("Name"),
                Column::new("Sow in").width(110.0),
                Column::new("Bags").width(76.0).at_end(),
                Column::new("Good until").width(104.0).at_end(),
            ]),
            shown: Vec::new(),
            picked: None,
            question: None,
            shows_about: false,
            is_dark: false,
            shows_kinds: true,
            news: String::from("Drop a seed file on this window to open it."),
        };
        if let Some(file) = file {
            desk.read(&file);
        }
        desk.look_up();
        desk
    }

    pub fn show(&mut self, ui: &mut Ui) {
        self.listen(ui);
        ui.margin(0.0);
        ui.set_theme(theme(self.is_dark));
        let mark = if self.book.is_changed() { "*" } else { "" };
        ui.set_title(format!("{}{mark} - {TITLE}", self.book.file_name()));
        ui.column(|ui| {
            self.menus(ui);
            self.middle(ui);
            self.foot(ui);
        })
        .gap(0.0)
        .width(Length::Fill(1.0))
        .height(Length::Fill(1.0));
        self.ask(ui);
        about(ui, &mut self.shows_about);
    }

    /// Keys, files that were dropped, and the button that closes the window.
    fn listen(&mut self, ui: &mut Ui) {
        if ui.shortcut("Ctrl+N") {
            self.add(Packet::new());
        }
        if ui.shortcut("Ctrl+S") {
            self.save();
        }
        if ui.shortcut("Delete") && self.picked.is_some() {
            self.question = Some(Question::Delete);
        }
        if let Some(file) = ui.dropped_files().pop() {
            self.read(&file);
        }
        if ui.close_asked() {
            self.close(ui);
        }
    }

    fn menus(&mut self, ui: &mut Ui) {
        ui.menu_bar(|ui| {
            ui.menu("File", |ui| {
                if ui.item("New seeds").keys("Ctrl+N").clicked() {
                    self.add(Packet::new());
                }
                let nothing_new = !self.book.is_changed();
                let save = ui.item("Save").keys("Ctrl+S").disabled(nothing_new);
                if save.clicked() {
                    self.save();
                }
                ui.separator();
                if ui.item("Close").clicked() {
                    self.close(ui);
                }
            });
            ui.menu("Seeds", |ui| self.packet_items(ui));
            ui.menu("View", |ui| {
                ui.check_item("Kinds", &mut self.shows_kinds);
                ui.check_item("Dark", &mut self.is_dark);
            });
            ui.menu("Help", |ui| {
                if ui.item("About Seedbook").clicked() {
                    self.shows_about = true;
                }
            });
        })
        .padding(4.0);
    }

    /// What can be done with the packet that was picked.
    fn packet_items(&mut self, ui: &mut Ui) {
        let Some(packet) = self.picked.map(|place| self.book.packets[place].clone()) else {
            ui.item("Nothing is picked").disabled(true);
            return;
        };
        let mut to_give = packet.to_give;
        if ui.item("Make a copy").clicked() {
            self.add(Packet {
                name: format!("{} (copy)", packet.name),
                ..packet
            });
        }
        if ui
            .check_item("Members may take some", &mut to_give)
            .changed()
        {
            self.change(|packet| packet.to_give = to_give);
        }
        ui.separator();
        if ui.item("Delete...").keys("Delete").clicked() {
            self.question = Some(Question::Delete);
        }
    }

    fn middle(&mut self, ui: &mut Ui) {
        if !self.shows_kinds {
            self.list_and_card(ui);
            return;
        }
        ui.split(Side::Left, 176.0, |ui, part| match part {
            Part::Panel => self.kinds(ui),
            Part::Rest => self.list_and_card(ui),
        });
    }

    fn list_and_card(&mut self, ui: &mut Ui) {
        ui.split(Side::Right, 300.0, |ui, part| match part {
            Part::Panel => self.card(ui),
            Part::Rest => self.list(ui),
        });
    }

    fn kinds(&mut self, ui: &mut Ui) {
        let mut picked = self.kind;
        ui.tree(|ui| {
            ui.branch("All seeds", |ui| {
                for kind in Kind::ALL {
                    let packets = self.book.packets.iter();
                    let count = packets.filter(|packet| packet.kind == kind).count();
                    let leaf = ui
                        .key(kind.name())
                        .leaf(format!("{}s ({count})", kind.name()));
                    if leaf.selected(self.kind == Some(kind)).clicked() {
                        picked = Some(kind);
                    }
                }
            })
            .selected(self.kind.is_none())
            .clicked()
            .then(|| picked = None);
        })
        .padding(8.0);
        if picked != self.kind {
            self.kind = picked;
            self.look_up();
        }
    }

    fn list(&mut self, ui: &mut Ui) {
        ui.column(|ui| {
            let search = ui
                .text_field("Search", &mut self.words)
                .hint("Search by name, month or note")
                .width(Length::Fill(1.0));
            if search.changed() {
                self.look_up();
            }
            let before = (self.table.sorted(), self.table.picked());
            let (book, shown) = (&self.book, &self.shown);
            ui.table(
                "All the seeds",
                &mut self.table,
                shown.len(),
                |ui, row, column| {
                    let packet = &book.packets[shown[row]];
                    match column {
                        0 => ui.text(&packet.name),
                        1 => ui.text(MONTHS[packet.sow]),
                        2 if packet.bags < FEW => ui.text(format!("{} left", packet.bags)),
                        2 => ui.text(packet.bags.to_string()),
                        _ => ui.quiet_text(packet.good_until.to_string()),
                    };
                },
            )
            .context_menu(|ui| self.packet_items(ui));
            if self.table.sorted() != before.0 {
                self.look_up();
            } else if self.table.picked() != before.1 {
                self.picked = self.table.picked().map(|row| self.shown[row]);
            }
        })
        .padding(12.0)
        .width(Length::Fill(1.0))
        .height(Length::Fill(1.0));
    }

    /// Everything about one packet, ready to be changed.
    fn card(&mut self, ui: &mut Ui) {
        let Some(place) = self.picked else {
            ui.column(|ui| {
                ui.quiet_text("Pick some seeds to see their card.");
            })
            .padding(16.0);
            return;
        };
        let packet = &mut self.book.packets[place];
        ui.scroll(|ui| {
            ui.key(place)
                .column(|ui| {
                    ui.quiet_text("Name");
                    ui.text_field("Name", &mut packet.name)
                        .width(Length::Fill(1.0));
                    ui.quiet_text("Kind");
                    let mut kind = packet.kind as usize;
                    if ui.select("Kind", &mut kind, &Kind::NAMES).changed() {
                        packet.kind = Kind::ALL[kind];
                    }
                    ui.quiet_text("Sow in");
                    ui.select("Sow in", &mut packet.sow, &MONTHS);
                    ui.quiet_text("Where it stands");
                    ui.radio_group(|ui| {
                        for light in Light::ALL {
                            ui.radio(light.name(), &mut packet.light, light);
                        }
                    });
                    ui.row(|ui| {
                        ui.quiet_text("Bags");
                        let mut bags = f64::from(packet.bags);
                        if ui.number_field("Bags", &mut bags, 0.0..=9999.0).changed() {
                            packet.bags = bags as u32;
                        }
                        ui.checkbox("To give away", &mut packet.to_give);
                    });
                    ui.quiet_text("Notes");
                    ui.text_area("Notes", &mut packet.notes)
                        .hint("Who it came from, and what it likes")
                        .width(Length::Fill(1.0));
                })
                .padding(12.0)
                .width(Length::Fill(1.0));
        });
    }

    fn foot(&mut self, ui: &mut Ui) {
        let bags: u32 = self.book.packets.iter().map(|packet| packet.bags).sum();
        let count = self.book.packets.len();
        ui.row(|ui| {
            ui.quiet_text(&self.news).one_line();
            ui.spacer();
            ui.quiet_text(format!("{count} kinds, {bags} bags"));
        })
        .padding(8.0)
        .width(Length::Fill(1.0));
    }

    fn ask(&mut self, ui: &mut Ui) {
        let (mut deletes, mut closes) = (
            self.question == Some(Question::Delete),
            self.question == Some(Question::Close),
        );
        let name = self
            .picked
            .map_or_else(String::new, |place| self.book.packets[place].name.clone());
        ui.dialog(format!("Delete {name}?"), &mut deletes, |ui| {
            ui.text("Its card goes for good once the book is saved.");
            ui.row(|ui| {
                if ui.main_button("Delete").clicked() {
                    self.delete();
                    self.question = None;
                }
                if ui.button("Keep it").clicked() {
                    self.question = None;
                }
            });
        });
        ui.dialog("Save before you go?", &mut closes, |ui| {
            ui.text("The book has changes that are not in the file yet.");
            ui.row(|ui| {
                if ui.main_button("Save and close").clicked() && self.save() {
                    ui.close_window();
                }
                if ui.button("Close without saving").clicked() {
                    ui.close_window();
                }
                if ui.button("Stay").clicked() {
                    self.question = None;
                }
            });
        });
        // Escape closes a question too.
        if !deletes && !closes {
            self.question = None;
        }
    }

    fn close(&mut self, ui: &mut Ui) {
        if self.book.is_changed() {
            self.question = Some(Question::Close);
        } else {
            ui.close_window();
        }
    }

    fn read(&mut self, file: &Path) {
        match Book::open(file) {
            Ok(book) => {
                self.news = format!("Opened {}.", book.file_name());
                self.book = book;
                self.picked = None;
                self.look_up();
            }
            Err(error) => self.news = format!("{} can't be opened: {error}", file.display()),
        }
    }

    /// Returns whether it worked.
    fn save(&mut self) -> bool {
        let saved = self.book.save();
        self.news = match &saved {
            Ok(()) => format!("Saved to {}.", self.book.file_name()),
            Err(error) => format!("It can't be saved: {error}"),
        };
        saved.is_ok()
    }

    fn add(&mut self, packet: Packet) {
        self.book.packets.push(packet);
        self.picked = Some(self.book.packets.len() - 1);
        self.words.clear();
        self.kind = None;
        self.look_up();
    }

    fn change(&mut self, change: impl FnOnce(&mut Packet)) {
        if let Some(place) = self.picked {
            change(&mut self.book.packets[place]);
        }
    }

    fn delete(&mut self) {
        if let Some(place) = self.picked.take() {
            let packet = self.book.packets.remove(place);
            self.news = format!("{} is gone. It comes back if you don't save.", packet.name);
            self.look_up();
        }
    }

    /// Finds what the table shows, in the order the user wants, and keeps the picked one picked.
    fn look_up(&mut self) {
        self.shown = self.book.find(&self.words, self.kind);
        if let Some(Sorted { column, backwards }) = self.table.sorted() {
            let packets = &self.book.packets;
            self.shown.sort_by(|&a, &b| {
                let (a, b) = (&packets[a], &packets[b]);
                match column {
                    0 => a.name.cmp(&b.name),
                    1 => a.sow.cmp(&b.sow),
                    2 => a.bags.cmp(&b.bags),
                    _ => a.good_until.cmp(&b.good_until),
                }
            });
            if backwards {
                self.shown.reverse();
            }
        }
        let row = self
            .picked
            .and_then(|picked| self.shown.iter().position(|&place| place == picked));
        self.table.pick(row);
        if row.is_none() {
            self.picked = None;
        }
    }
}

fn about(ui: &mut Ui, shows: &mut bool) {
    let mut done = false;
    ui.dialog("About Seedbook", shows, |ui| {
        ui.text("An example of a small app made with Kroma, in about 600 lines.");
        ui.link(
            "See how it is made",
            "https://github.com/cresmarmat-an/kroma",
        );
        done = ui.button("Close").clicked();
    });
    *shows &= !done;
}
