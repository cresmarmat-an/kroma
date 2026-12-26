//! The sheet: an index of fonts on the left, and the picked one in large and small letters.

use std::fs;
use std::path::Path;

use kroma::{Area, Color, Length, Look, Painter, Role, State, Style, TextPlace, Theme, Ui, rgb};

const PAPER: Color = rgb(0xeff0ee);
const BLACK: Color = rgb(0x17171a);
const RED: Color = rgb(0xe3062a);
const GRAY: Color = rgb(0x6d6e70);

/// The font that the sheet opens with.
const FIRST: &str = "Bodoni Moda";
pub const FILES: [&[u8]; 4] = [
    include_bytes!("files/Bodoni.ttf"),
    include_bytes!("files/BodoniItalic.ttf"),
    include_bytes!("files/BodoniBlack.ttf"),
    include_bytes!("files/BodoniBlackItalic.ttf"),
];

const INDEX: f32 = 236.0;
const EDGE: f32 = 26.0;
const POSTER: f32 = 300.0;
/// The sizes of the lines that get smaller, and how much room each line has.
const STEPS: [(f32, f32); 6] = [
    (56.0, 62.0),
    (34.0, 42.0),
    (22.0, 29.0),
    (16.0, 23.0),
    (12.0, 18.0),
    (9.0, 14.0),
];
const LETTERS: [&str; 3] = [
    "ABCDEFGHIJKLMNOPQRSTUVWXYZ",
    "abcdefghijklmnopqrstuvwxyz",
    "0123456789&@?!%#$()[]{}*+=",
];

pub fn theme() -> Theme {
    let field = Style::new().fill(PAPER).border(1.0, BLACK).radius(0.0);
    let mut theme = Theme::light()
        .accent(RED)
        .radius(0.0)
        .control("window", Style::new().padding(0.0, 0.0))
        .control("text_field", field);
    theme.background = PAPER;
    theme.text = BLACK;
    theme.text_quiet = GRAY;
    theme
}

/// What all letters on the sheet are set in.
#[derive(Clone)]
struct Type {
    family: String,
    weight: f32,
    is_italic: bool,
}

impl Type {
    fn set(&self, paint: &mut Painter, size: f32, draw: impl FnOnce(&mut Painter)) {
        paint.font(self.family.as_str(), |paint| {
            paint.lettered(size, self.weight, |paint| {
                if self.is_italic {
                    paint.italic(draw);
                } else {
                    draw(paint);
                }
            });
        });
    }
}

pub struct Sheet {
    picked: Type,
    search: String,
    sample: String,
    letter: char,
    /// What came of the last file that was dropped here.
    news: String,
    /// Whether the index still has to show the picked font.
    is_hidden: bool,
}

impl Sheet {
    pub fn new() -> Self {
        Self {
            picked: Type {
                family: FIRST.to_owned(),
                weight: 900.0,
                is_italic: false,
            },
            search: String::new(),
            sample: "Five big quacking zephyrs".to_owned(),
            letter: 'g',
            news: "Drop a font file on the sheet to add it.".to_owned(),
            is_hidden: true,
        }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        for file in ui.dropped_files() {
            self.add(ui, &file);
        }
        ui.row(|ui| {
            ui.column(|ui| self.index(ui))
                .gap(10.0)
                .style(Style::new().padding(EDGE / 2.0, EDGE))
                .width(INDEX)
                .height(Length::Fill(1.0));
            rule(ui, 2.0.into(), Length::Fill(1.0));
            ui.column(|ui| self.letters(ui))
                .gap(0.0)
                .style(Style::new().padding(EDGE, 0.0))
                .width(Length::Fill(1.0))
                .height(Length::Fill(1.0));
        })
        .gap(0.0)
        .width(Length::Fill(1.0))
        .height(Length::Fill(1.0));
    }

    fn add(&mut self, ui: &mut Ui, file: &Path) {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let outcome = fs::read(file)
            .map_err(|error| error.to_string())
            .and_then(|bytes| ui.add_font(bytes).map_err(|error| error.to_string()));
        self.news = match outcome {
            Ok(families) => match families.into_iter().next() {
                Some(family) => {
                    let news = format!("Added {family}.");
                    self.picked.family = family;
                    self.search.clear();
                    self.is_hidden = true;
                    news
                }
                None => format!("{name} has no font in it."),
            },
            Err(error) => format!("{name}: {error}"),
        };
    }

    fn index(&mut self, ui: &mut Ui) {
        const ROW: f32 = 31.0;
        ui.text_field("Find a font", &mut self.search)
            .hint("Find a font")
            .width(Length::Fill(1.0));
        let wanted = self.search.to_lowercase();
        let names = ui.font_names();
        let found: Vec<&String> = names
            .iter()
            .filter(|name| name.to_lowercase().contains(&wanted))
            .collect();
        let list = ui
            .list(found.len(), ROW, |ui, index| {
                let name = found[index];
                let row = ui
                    .button(name)
                    .style(
                        Style::new()
                            .font(name.as_str())
                            .font_size(17.0)
                            .font_weight(400.0),
                    )
                    .look(index_line(*name == self.picked.family))
                    .width(Length::Fill(1.0))
                    .height(ROW);
                if row.clicked() {
                    self.picked.family.clone_from(name);
                }
            })
            .padding(0.0);
        if self.is_hidden {
            let place = found.iter().position(|name| **name == self.picked.family);
            if let Some(place) = place {
                let top = place as f32 * ROW;
                list.show((top - 4.0 * ROW).max(0.0)..top + 5.0 * ROW);
            }
            self.is_hidden = false;
        }
        ui.quiet_text(match found.len() {
            1 => "1 font".to_owned(),
            count => format!("{count} fonts"),
        });
    }

    fn letters(&mut self, ui: &mut Ui) {
        let (picked, letter) = (self.picked.clone(), self.letter);
        ui.custom(Role::Heading, &self.picked.family)
            .size(Length::Fill(1.0), POSTER)
            .draw(move |paint: &mut Painter, poster: &State| {
                draw_poster(paint, poster.area, &picked, letter);
            });
        rule(ui, Length::Fill(1.0), 2.0.into());
        self.weights(ui);
        rule(ui, Length::Fill(1.0), 1.0.into());
        ui.row(|ui| {
            ui.text_field("Words to set", &mut self.sample)
                .width(Length::Fill(1.0));
            ui.quiet_text(&self.news);
        })
        .gap(16.0)
        .style(Style::new().padding(0.0, 12.0))
        .width(Length::Fill(1.0));
        let (picked, words) = (self.picked.clone(), self.sample.clone());
        let height = STEPS.iter().map(|(_, room)| room).sum::<f32>();
        ui.custom(Role::Text, &self.sample)
            .size(Length::Fill(1.0), height)
            .draw(move |paint: &mut Painter, lines: &State| {
                draw_steps(paint, lines.area, &picked, &words);
            });
        ui.spacer();
        for letters in LETTERS {
            ui.row(|ui| {
                for letter in letters.chars() {
                    let look = self.cell(letter);
                    let cell = ui.button(letter.to_string()).look(look);
                    if cell.width(Length::Fill(1.0)).height(36.0).clicked() {
                        self.letter = letter;
                    }
                }
            })
            .gap(0.0)
            .width(Length::Fill(1.0));
        }
        ui.row(|_| {}).height(EDGE / 2.0);
    }

    fn weights(&mut self, ui: &mut Ui) {
        const NAMES: [&str; 9] = [
            "Thin",
            "Extra light",
            "Light",
            "Regular",
            "Medium",
            "Semibold",
            "Bold",
            "Extra bold",
            "Black",
        ];
        const HEIGHT: f32 = 74.0;
        ui.row(|ui| {
            for (step, name) in NAMES.into_iter().enumerate() {
                let kind = Type {
                    weight: 100.0 * (step + 1) as f32,
                    ..self.picked.clone()
                };
                let (weight, is_picked) = (kind.weight, kind.weight == self.picked.weight);
                let button = ui
                    .button(name)
                    .style(Style::new().padding(0.0, 0.0))
                    .look(kind_look(kind, is_picked));
                if button.width(Length::Fill(1.0)).height(HEIGHT).clicked() {
                    self.picked.weight = weight;
                }
            }
            let kind = Type {
                is_italic: true,
                ..self.picked.clone()
            };
            let look = kind_look(kind, self.picked.is_italic);
            ui.custom(Role::Switch, "Italic")
                .size(Length::Fill(1.0), HEIGHT)
                .toggles(&mut self.picked.is_italic)
                .draw(look);
        })
        .gap(0.0)
        .width(Length::Fill(1.0));
    }

    /// One letter of the alphabet at the bottom, which fills the poster when it is clicked.
    fn cell(&self, letter: char) -> impl Look + use<> {
        let (kind, is_picked) = (self.picked.clone(), letter == self.letter);
        move |paint: &mut Painter, cell: &State| {
            if is_picked {
                paint.rect(cell.area, RED);
            }
            let color = if is_picked {
                PAPER
            } else {
                BLACK.mix(RED, cell.hover_amount)
            };
            kind.set(paint, 20.0, |paint| {
                paint.text(cell.area, cell.label, color)
            });
        }
    }
}

fn rule(ui: &mut Ui, width: Length, height: Length) {
    ui.custom(Role::Group, "")
        .size(width, height)
        .draw(|paint: &mut Painter, line: &State| paint.rect(line.area, BLACK));
}

/// A name in its own font. The picked one is printed the other way around.
fn index_line(is_picked: bool) -> impl Look {
    move |paint: &mut Painter, line: &State| {
        if is_picked {
            paint.rect(line.area, BLACK);
        }
        let color = if is_picked {
            PAPER
        } else {
            BLACK.mix(RED, line.hover_amount)
        };
        let words = line.area.across(8.0);
        let words = Area {
            width: line.area.width - 16.0,
            ..words
        };
        paint.text_at(words, line.label, color, TextPlace::Line);
    }
}

/// A letter in one weight, with the name of the weight below it.
fn kind_look(kind: Type, is_picked: bool) -> impl Look {
    move |paint: &mut Painter, button: &State| {
        let area = button.area;
        if is_picked {
            paint.rect(area, BLACK);
        }
        let color = if is_picked {
            PAPER
        } else {
            BLACK.mix(RED, button.hover_amount)
        };
        let letter = Area {
            height: area.height - 24.0,
            ..area
        };
        kind.set(paint, 32.0, |paint| paint.text(letter, "a", color));
        let name = Area {
            height: 24.0,
            ..area
        }
        .down(area.height - 27.0);
        paint.lettered(12.0, 500.0, |paint| paint.text(name, button.label, color));
    }
}

/// One huge letter in red, and the name of the font printed over it in black.
fn draw_poster(paint: &mut Painter, area: Area, kind: &Type, letter: char) {
    const HUGE: f32 = 430.0;
    const LARGEST: f32 = 96.0;
    paint.clipped(area, 0.0, |paint| {
        kind.set(paint, HUGE, |paint| {
            let letter = letter.to_string();
            let room = paint.text_size(&letter);
            let place = Area::new(
                area.right() - room.width - 6.0,
                area.center().y - room.height * 0.56,
                room.width,
                room.height,
            );
            paint.text(place, &letter, RED);
        });
        // Long names get smaller letters instead of a second line.
        let mut wide = 0.0;
        kind.set(paint, LARGEST, |paint| {
            wide = paint.text_size(&kind.family).width
        });
        let size = LARGEST * (area.width * 0.86 / wide.max(1.0)).min(1.0);
        kind.set(paint, size, |paint| {
            let room = paint.text_size(&kind.family);
            let top = area.bottom() - room.height - 10.0;
            let place = Area::new(area.x, top, room.width, room.height);
            paint.text(place, &kind.family, BLACK);
        });
    });
}

/// The same words again and again, each time smaller.
fn draw_steps(paint: &mut Painter, area: Area, kind: &Type, words: &str) {
    const NUMBERS: f32 = 34.0;
    let mut top = area.y;
    for (size, room) in STEPS {
        let line = Area::new(area.x, top, area.width, room);
        paint.lettered(12.0, 500.0, |paint| {
            let number = format!("{size:.0}");
            let room = paint.text_size(&number);
            let middle = line.center().y - room.height / 2.0;
            paint.text(
                Area::new(line.x, middle, room.width, room.height),
                &number,
                RED,
            );
        });
        let words_area = Area::new(line.x + NUMBERS, top, line.width - NUMBERS, room);
        kind.set(paint, size, |paint| {
            paint.text_at(words_area, words, BLACK, TextPlace::Line);
        });
        top += room;
    }
}
