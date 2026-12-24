//! A settings window: text fields, a password, switches and sliders in a form that scrolls.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use kroma::{Align, Length, Ui};

struct Settings {
    name: String,
    email: String,
    password: String,
    search: String,
    autosave: bool,
    minutes: f32,
    status: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            name: "Ada Lovelace".to_owned(),
            email: String::new(),
            password: String::new(),
            search: String::new(),
            autosave: true,
            minutes: 5.0,
            status: "Nothing has changed yet".to_owned(),
        }
    }
}

/// Every key combination the search field looks through.
const SHORTCUTS: [(&str, &str); 8] = [
    ("Save", "Ctrl+S"),
    ("Save as", "Ctrl+Shift+S"),
    ("Undo", "Ctrl+Z"),
    ("Redo", "Ctrl+Y"),
    ("Find", "Ctrl+F"),
    ("Replace", "Ctrl+H"),
    ("Next tab", "Ctrl+Tab"),
    ("Close tab", "Ctrl+W"),
];

fn main() -> kroma::Result {
    let mut settings = Settings::default();
    kroma::app("Settings").size(560.0, 620.0).run(move |ui| {
        ui.heading("Settings");
        ui.scroll(|ui| {
            account(ui, &mut settings);
            saving(ui, &mut settings);
            shortcuts(ui, &mut settings.search);
        });
        ui.quiet_text(&settings.status);
    })
}

fn account(ui: &mut Ui, settings: &mut Settings) {
    let mut sent = false;
    ui.card(|ui| {
        row(ui, "Name", |ui| {
            if ui.text_field("Name", &mut settings.name).changed() {
                settings.status = format!("You are called {}", settings.name);
            }
        });
        row(ui, "Email", |ui| {
            let field = ui.text_field("Email", &mut settings.email);
            sent |= field.hint("you@example.com").submitted();
        });
        row(ui, "Password", |ui| {
            sent |= ui
                .password_field("Password", &mut settings.password)
                .submitted();
        });
        sent |= ui.main_button("Sign in").clicked();
    })
    .width(Length::Fill(1.0));
    if sent {
        settings.status = format!("Signing in as {}", settings.email);
    }
}

fn saving(ui: &mut Ui, settings: &mut Settings) {
    ui.card(|ui| {
        ui.toggle("Save by itself", &mut settings.autosave);
        row(
            ui,
            &format!("Every {:.0} minutes", settings.minutes),
            |ui| {
                ui.slider("Minutes between saves", &mut settings.minutes, 1.0..=30.0)
                    .disabled(!settings.autosave);
            },
        );
    })
    .width(Length::Fill(1.0));
}

fn shortcuts(ui: &mut Ui, search: &mut String) {
    ui.card(|ui| {
        ui.text_field("Find a shortcut", search)
            .hint("Find a shortcut")
            .width(Length::Fill(1.0));
        let wanted = search.to_lowercase();
        for (name, keys) in SHORTCUTS {
            if name.to_lowercase().contains(&wanted) {
                row(ui, name, |ui| {
                    ui.quiet_text(keys);
                });
            }
        }
    })
    .width(Length::Fill(1.0));
}

/// Words on the left, and what belongs to them in a column of its own.
fn row(ui: &mut Ui, words: &str, content: impl FnOnce(&mut Ui)) {
    ui.row(|ui| {
        ui.text(words).width(140.0);
        content(ui);
    })
    .align(Align::Center);
}
