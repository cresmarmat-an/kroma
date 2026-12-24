//! A font picker: every font on the computer in its own letters, and fonts from a file.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::fs;

use kroma::{Length, Look, Painter, State, Style, TextPlace, Ui};

struct Picker {
    family: String,
    search: String,
    sample: String,
    size: f32,
    weight: f32,
    italic: bool,
    path: String,
    status: String,
}

impl Default for Picker {
    fn default() -> Self {
        Self {
            family: kroma::BUILT_IN_FONT.to_owned(),
            search: String::new(),
            sample: "The quick brown fox jumps over 13 lazy dogs.".to_owned(),
            size: 40.0,
            weight: 400.0,
            italic: false,
            path: String::new(),
            status: "Add a TTF or OTF file by its path".to_owned(),
        }
    }
}

fn main() -> kroma::Result {
    let mut picker = Picker::default();
    kroma::app("Fonts").size(900.0, 600.0).run(move |ui| {
        ui.row(|ui| {
            ui.column(|ui| families(ui, &mut picker))
                .width(280.0)
                .height(Length::Fill(1.0));
            ui.column(|ui| preview(ui, &mut picker))
                .width(Length::Fill(1.0))
                .height(Length::Fill(1.0));
        })
        .gap(24.0)
        .width(Length::Fill(1.0))
        .height(Length::Fill(1.0));
    })
}

fn families(ui: &mut Ui, picker: &mut Picker) {
    ui.text_field("Find a font", &mut picker.search)
        .hint("Find a font")
        .width(Length::Fill(1.0));
    let wanted = picker.search.to_lowercase();
    let names = ui.font_names();
    let found: Vec<&String> = names
        .iter()
        .filter(|name| name.to_lowercase().contains(&wanted))
        .collect();
    ui.quiet_text(format!("{} fonts", found.len()));
    ui.list(found.len(), 36.0, |ui, index| {
        let name = found[index];
        let row = ui
            .button(name)
            .style(
                Style::new()
                    .font(name.as_str())
                    .font_size(16.0)
                    .font_weight(400.0),
            )
            .look(row_look(*name == picker.family))
            .width(Length::Fill(1.0));
        if row.clicked() {
            picker.family.clone_from(name);
        }
    });
}

fn preview(ui: &mut Ui, picker: &mut Picker) {
    ui.heading(&picker.family);
    ui.text_field("Sample", &mut picker.sample)
        .width(Length::Fill(1.0));
    ui.text(format!("Size {:.0}", picker.size));
    ui.slider("Size", &mut picker.size, 8.0..=120.0);
    ui.text(format!("Weight {:.0}", picker.weight));
    ui.slider("Weight", &mut picker.weight, 100.0..=900.0);
    ui.toggle("Italic", &mut picker.italic);
    ui.scroll(|ui| {
        let letters = Style::new()
            .font(picker.family.as_str())
            .font_size(picker.size)
            .font_weight(picker.weight)
            .italic(picker.italic);
        ui.text(&picker.sample).style(letters);
    });
    ui.row(|ui| {
        let entered = ui
            .text_field("Font file", &mut picker.path)
            .hint("/path/to/font.ttf")
            .width(Length::Fill(1.0))
            .submitted();
        if ui.button("Add font").clicked() || entered {
            picker.status = add_file(ui, &picker.path, &mut picker.family);
        }
    })
    .width(Length::Fill(1.0));
    ui.quiet_text(&picker.status);
}

/// Adds a font from a file, picks it, and says how that went.
fn add_file(ui: &mut Ui, path: &str, family: &mut String) -> String {
    let file = match fs::read(path) {
        Ok(file) => file,
        Err(error) => return format!("{path}: {error}"),
    };
    match ui.add_font(file) {
        Ok(names) => {
            family.clone_from(&names[0]);
            format!("Added {}", names.join(", "))
        }
        Err(error) => format!("{path}: {error}"),
    }
}

/// A name in its own font, on a background that shows which one is picked.
fn row_look(picked: bool) -> impl Look {
    move |paint: &mut Painter, row: &State| {
        let accent = row.theme.accent;
        let shown = if picked { 1.0 } else { 0.3 * row.hover_amount };
        paint.rounded(row.area, 6.0, accent.alpha(shown));
        let color = if picked {
            accent.readable_text()
        } else {
            row.theme.text
        };
        paint.text_at(row.content(), row.label, color, TextPlace::Start);
    }
}
