//! The window: tools on the left, the picture in the middle, colors on the right, film below.

use std::time::{Duration, Instant};

use kroma::{
    Align, Area, Color, Container, Cursor, Length, Painter, Point, Role, State, Style, Ui,
};

use crate::art::{self, Tool};
use crate::sprite::{CLEAR, COLORS, Cell, HEIGHT, History, Sprite, WIDTH};

const MENU: f32 = 34.0;
const FILM: f32 = 134.0;
const GAP: f32 = 22.0;
const TOOLS: f32 = 60.0;
const SIDE: f32 = 236.0;
/// Pictures a second.
const SPEEDS: std::ops::RangeInclusive<f32> = 1.0..=24.0;

pub struct Bench {
    sprite: Sprite,
    history: History,
    tool: Tool,
    /// The number of the color on the pencil.
    color: u8,
    picked: usize,
    /// The cell that the pencil is on while the button is down.
    stroke: Option<Cell>,
    /// Whether a color is being mixed, which counts as one change.
    is_mixing: bool,
    is_playing: bool,
    speed: f32,
    /// The picture that the animation shows, and since when.
    shown: usize,
    since: Instant,
    shows_lines: bool,
    shows_ghost: bool,
}

impl Bench {
    pub fn new() -> Self {
        Self {
            sprite: Sprite::frog(),
            history: History::default(),
            tool: Tool::Pencil,
            color: 2,
            picked: 0,
            stroke: None,
            is_mixing: false,
            is_playing: true,
            speed: 8.0,
            shown: 0,
            since: Instant::now(),
            shows_lines: true,
            shows_ghost: true,
        }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        self.play_on(ui);
        self.listen(ui);
        let window = ui.window_size();
        ui.column(|ui| {
            self.menus(ui);
            let mat = Area::new(0.0, MENU, window.width, window.height - MENU - FILM);
            drawing(ui, mat, art::mat);
            self.tools(ui);
            self.canvas(ui, mat);
            let right = window.width - GAP - SIDE;
            self.preview(ui, (right, MENU + GAP));
            self.palette(ui, (right, MENU + GAP + 252.0));
            self.film(ui, Area::new(0.0, mat.bottom(), window.width, FILM));
        })
        .width(Length::Fill(1.0))
        .height(Length::Fill(1.0));
    }

    fn listen(&mut self, ui: &mut Ui) {
        for (tool, _, key) in Tool::ALL {
            if ui.shortcut(key) {
                self.tool = tool;
            }
        }
        if ui.shortcut("Ctrl+Z") {
            self.undo();
        }
        if ui.shortcut("Ctrl+Y") | ui.shortcut("Ctrl+Shift+Z") {
            self.redo();
        }
        if ui.shortcut("Ctrl+D") {
            self.copy(self.picked);
        }
    }

    fn undo(&mut self) {
        self.history.undo(&mut self.sprite);
        self.picked = self.picked.min(self.sprite.frames.len() - 1);
    }

    fn redo(&mut self) {
        self.history.redo(&mut self.sprite);
        self.picked = self.picked.min(self.sprite.frames.len() - 1);
    }

    fn play_on(&mut self, ui: &mut Ui) {
        // People who want no movement get still pictures, and can go through them on the film.
        if self.is_playing && !ui.wants_calm() {
            let turn = Duration::from_secs_f32(1.0 / self.speed);
            if self.since.elapsed() >= turn {
                self.shown += 1;
                self.since = Instant::now();
            }
            // The window sleeps between two pictures instead of drawing the same one again.
            ui.wake_after(turn.saturating_sub(self.since.elapsed()));
        }
        self.shown %= self.sprite.frames.len();
    }

    fn change(&mut self, change: impl FnOnce(&mut Sprite)) {
        self.history.remember(&self.sprite);
        change(&mut self.sprite);
    }

    fn menus(&mut self, ui: &mut Ui) {
        ui.menu_bar(|ui| {
            ui.menu("Edit", |ui| {
                let undo = ui.item("Undo").keys("Ctrl+Z");
                if undo.disabled(!self.history.can_undo()).clicked() {
                    self.undo();
                }
                let redo = ui.item("Redo").keys("Ctrl+Y");
                if redo.disabled(!self.history.can_redo()).clicked() {
                    self.redo();
                }
            });
            ui.menu("Picture", |ui| self.picture_items(ui, self.picked));
            ui.menu("View", |ui| {
                ui.check_item("Lines", &mut self.shows_lines);
                ui.check_item("Picture before", &mut self.shows_ghost);
            });
        })
        .style(Style::new().fill(art::CARD))
        .padding(3.0)
        .width(Length::Fill(1.0))
        .height(MENU);
    }

    fn picture_items(&mut self, ui: &mut Ui, index: usize) {
        if ui.item("Copy to a new one").keys("Ctrl+D").clicked() {
            self.copy(index);
        }
        let last = self.sprite.frames.len() - 1;
        if ui.item("Move left").disabled(index == 0).clicked() {
            self.change(|sprite| sprite.frames.swap(index, index - 1));
            self.picked = index - 1;
        }
        if ui.item("Move right").disabled(index == last).clicked() {
            self.change(|sprite| sprite.frames.swap(index, index + 1));
            self.picked = index + 1;
        }
        ui.separator();
        if ui.item("Delete").disabled(last == 0).clicked() {
            self.change(|sprite| {
                sprite.frames.remove(index);
            });
            self.picked = self.picked.min(last - 1);
        }
    }

    fn copy(&mut self, index: usize) {
        self.change(|sprite| {
            let copy = sprite.frames[index].clone();
            sprite.frames.insert(index + 1, copy);
        });
        self.picked = index + 1;
    }

    fn tools(&mut self, ui: &mut Ui) {
        on_card(ui, (GAP, MENU + GAP), |ui| {
            for (tool, name, key) in Tool::ALL {
                let is_on = tool == self.tool;
                let button = ui
                    .button(name)
                    .look(move |paint: &mut Painter, button: &State| {
                        tool.draw(paint, button, is_on);
                    })
                    .width(TOOLS - 16.0)
                    .height(TOOLS - 16.0)
                    .tooltip(format!("{name} ({key})"));
                if button.clicked() {
                    self.tool = tool;
                }
            }
        })
        .gap(4.0);
    }

    fn canvas(&mut self, ui: &mut Ui, mat: Area) {
        let left = GAP + TOOLS + GAP;
        let room_across = mat.width - left - SIDE - 2.0 * GAP - 12.0;
        let room_down = mat.height - 2.0 * GAP - 12.0;
        let cell = (room_across / WIDTH as f32).min(room_down / HEIGHT as f32);
        let cell = cell.floor().max(4.0);
        let (width, height) = (cell * WIDTH as f32, cell * HEIGHT as f32);
        let x = left + 6.0 + ((room_across - width) / 2.0).max(0.0).floor();
        let y = mat.y + GAP + 6.0 + ((room_down - height) / 2.0).max(0.0).floor();
        ui.at(x, y, |ui| {
            let mut canvas = ui
                .custom(Role::Image, "Drawing")
                .size(width, height)
                .draggable();
            let cell_at = |at: Point| {
                let index = |at: f32, count: usize| ((at / cell).max(0.0) as usize).min(count - 1);
                (index(at.x, WIDTH), index(at.y, HEIGHT))
            };
            let held = canvas.held_at().map(cell_at);
            let under_mouse = canvas.hovered_at().map(cell_at);
            self.draw_with_tool(held);

            let frames = &self.sprite.frames;
            let (picture, colors) = (frames[self.picked].clone(), self.sprite.colors);
            let ghost = self.shows_ghost && self.picked > 0;
            let ghost = ghost.then(|| frames[self.picked - 1].clone());
            let shows_lines = self.shows_lines;
            let pointed = held.or(under_mouse);
            canvas
                .draw(move |paint: &mut Painter, canvas: &State| {
                    let area = canvas.area;
                    art::paper(paint, area, shows_lines);
                    if let Some(ghost) = &ghost {
                        paint.faded(0.16, |paint| art::frame(paint, area, ghost, &colors));
                    }
                    art::frame(paint, area, &picture, &colors);
                    if let Some((x, y)) = pointed {
                        let (x, y) = (area.x + x as f32 * cell, area.y + y as f32 * cell);
                        let place = Area::new(x, y, cell, cell);
                        paint.outline(place, 0.0, 2.0, art::PAPER);
                        paint.outline(place.grow(1.5), 0.0, 1.5, art::ORANGE);
                    }
                })
                .cursor(Cursor::Cross);
        });
    }

    fn draw_with_tool(&mut self, held: Option<Cell>) {
        let Some(cell) = held else {
            self.stroke = None;
            return;
        };
        let started = self.stroke.is_none();
        let from = self.stroke.replace(cell).unwrap_or(cell);
        if !started && from == cell {
            return;
        }
        if self.tool == Tool::Dropper {
            self.color = self.sprite.frames[self.picked].at(cell);
            return;
        }
        if started {
            self.history.remember(&self.sprite);
        }
        let picture = &mut self.sprite.frames[self.picked];
        match self.tool {
            Tool::Pencil => picture.line(from, cell, self.color),
            Tool::Eraser => picture.line(from, cell, CLEAR),
            Tool::Bucket => picture.fill(cell, self.color),
            Tool::Dropper => {}
        }
    }

    fn preview(&mut self, ui: &mut Ui, place: (f32, f32)) {
        // The menus may have taken a picture away since.
        let index = self.shown.min(self.sprite.frames.len() - 1);
        let (picture, colors) = (self.sprite.frames[index].clone(), self.sprite.colors);
        on_card(ui, place, |ui| {
            const SCALE: f32 = 6.0;
            ui.custom(Role::Image, "The animation")
                .size(SIDE - 16.0, HEIGHT as f32 * SCALE + 16.0)
                .draw(move |paint: &mut Painter, screen: &State| {
                    let area = screen.area;
                    paint.rect(area, art::PAPER);
                    let width = WIDTH as f32 * SCALE;
                    let image = Area::new(
                        area.center().x - width / 2.0,
                        area.y + 8.0,
                        width,
                        area.height - 16.0,
                    );
                    art::frame(paint, image, &picture, &colors);
                });
            ui.row(|ui| {
                let is_playing = self.is_playing;
                let label = if is_playing { "Pause" } else { "Play" };
                let play = ui.button(label).width(40.0).height(32.0);
                let play = play.look(move |paint: &mut Painter, button: &State| {
                    art::play(paint, button, is_playing);
                });
                if play.clicked() {
                    self.is_playing = !self.is_playing;
                }
                ui.slider("Pictures a second", &mut self.speed, SPEEDS)
                    .width(112.0);
                ui.text(format!("{:.0} / s", self.speed));
            })
            .gap(8.0);
        });
    }

    fn palette(&mut self, ui: &mut Ui, place: (f32, f32)) {
        const ACROSS: usize = 8;
        on_card(ui, place, |ui| {
            for start in (0..COLORS).step_by(ACROSS) {
                ui.row(|ui| {
                    for number in start..start + ACROSS {
                        self.swatch(ui, number);
                    }
                })
                .gap(4.0);
            }
            if self.color == CLEAR {
                ui.text("Lets the paper through")
                    .style(Style::new().padding(0.0, 6.0));
            } else {
                self.mix(ui);
            }
        });
    }

    fn swatch(&mut self, ui: &mut Ui, number: usize) {
        let is_picked = number == usize::from(self.color);
        let color = (number != usize::from(CLEAR)).then(|| self.sprite.colors[number]);
        let name = match color {
            Some(_) => format!("Color {number}"),
            None => "No color".to_owned(),
        };
        let swatch = ui
            .button(name)
            .look(move |paint: &mut Painter, button: &State| {
                art::swatch(paint, button, color, is_picked);
            })
            .style(Style::new().padding(0.0, 0.0))
            .width(24.0)
            .height(24.0);
        if swatch.clicked() {
            self.color = number as u8;
        }
    }

    /// Three sliders that change the picked color everywhere it is used.
    fn mix(&mut self, ui: &mut Ui) {
        let number = usize::from(self.color);
        let old = self.sprite.colors[number];
        let mut parts = [old.red, old.green, old.blue].map(|part| part * 255.0);
        let mut is_held = false;
        for (part, name) in parts.iter_mut().zip(["Red", "Green", "Blue"]) {
            ui.row(|ui| {
                ui.text(name).width(38.0);
                is_held |= ui.slider(name, part, 0.0..=255.0).width(134.0).pressed();
                ui.text(format!("{part:.0}"));
            })
            .gap(6.0)
            .align(Align::Center);
        }
        let [red, green, blue] = parts.map(|part| part.round() / 255.0);
        let new = Color {
            red,
            green,
            blue,
            ..old
        };
        if new != old {
            if !self.is_mixing {
                self.history.remember(&self.sprite);
            }
            self.sprite.colors[number] = new;
        }
        self.is_mixing = is_held;
    }

    fn film(&mut self, ui: &mut Ui, area: Area) {
        const PICTURE: f32 = 96.0;
        const HOLES: f32 = 16.0;
        drawing(ui, area, art::film);
        ui.at(area.x, area.y + HOLES, |ui| {
            ui.scroll_across(|ui| {
                for index in 0..self.sprite.frames.len() {
                    self.exposure(ui, index, PICTURE);
                }
                let new = ui.button("New picture").look(art::blank);
                let new = new.width(PICTURE).height(FILM - 42.0);
                if new.tooltip("Copy the picked picture").clicked() {
                    self.copy(self.picked);
                }
            })
            .gap(14.0)
            .padding(0.0)
            .style(Style::new().padding(GAP, 5.0))
            .height(area.height - 2.0 * HOLES)
            .width(area.width);
        });
    }

    fn exposure(&mut self, ui: &mut Ui, index: usize, width: f32) {
        // The menu of the right button can delete pictures that come later in this frame.
        let Some(picture) = self.sprite.frames.get(index).cloned() else {
            return;
        };
        let (colors, is_picked) = (self.sprite.colors, index == self.picked);
        let button = ui
            .key(index)
            .button(format!("Picture {}", index + 1))
            .look(move |paint: &mut Painter, button: &State| {
                art::exposure(paint, button, &picture, &colors, index + 1, is_picked);
            })
            .width(width)
            .height(FILM - 42.0)
            .context_menu(|ui| self.picture_items(ui, index));
        if button.clicked() {
            self.picked = index;
        }
    }
}

/// Puts things below each other on a piece of card.
fn on_card<'a, 'b>(
    ui: &'a mut Ui<'_, 'b>,
    (x, y): (f32, f32),
    content: impl FnOnce(&mut Ui),
) -> Container<'a, 'b> {
    let card = Style::new()
        .fill(art::CARD)
        .radius(4.0)
        .shadow(art::SHADE, 2.0, 0.0);
    ui.at(x, y, content).padding(8.0).style(card)
}

/// A drawing that lies under everything that comes after it.
fn drawing(ui: &mut Ui, area: Area, draw: impl Fn(&mut Painter, Area) + 'static) {
    ui.at(area.x, area.y, |ui| {
        ui.custom(Role::Group, "")
            .size(area.width, area.height)
            .draw(move |paint: &mut Painter, state: &State| draw(paint, state.area));
    });
}
