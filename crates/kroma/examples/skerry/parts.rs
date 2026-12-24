//! Small pieces that several panels share.

use kroma::{Area, Color, Length, Look, Painter, Point, Role, State, Style, Ui};

use crate::ink::{BODY, INK, LINE, MAGENTA, NORMAL, PAPER, QUIET, SEMIBOLD, SMALL};

/// How words are set.
#[derive(Clone, Copy, Debug)]
pub struct Type {
    pub size: f32,
    pub weight: f32,
    pub italic: bool,
}

impl Type {
    pub const fn new(size: f32, weight: f32) -> Self {
        Self {
            size,
            weight,
            italic: false,
        }
    }

    pub const fn italic(self) -> Self {
        Self {
            italic: true,
            ..self
        }
    }

    fn set(self, paint: &mut Painter, draw: impl FnOnce(&mut Painter)) {
        paint.lettered(self.size, self.weight, |paint| {
            if self.italic {
                paint.italic(draw);
            } else {
                draw(paint);
            }
        });
    }
}

/// Which part of the words is at the place they are given.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Side {
    Left,
    Middle,
    Right,
}

/// Writes one line. The place is halfway down the letters. Returns how wide the line is.
pub fn write(
    paint: &mut Painter,
    place: Point,
    words: &str,
    letters: Type,
    color: Color,
    side: Side,
) -> f32 {
    let mut width = 0.0;
    letters.set(paint, |paint| {
        let size = paint.text_size(words);
        let left = match side {
            Side::Left => place.x,
            Side::Middle => place.x - size.width / 2.0,
            Side::Right => place.x - size.width,
        };
        let line = Area::new(left, place.y - size.height / 2.0, size.width, size.height);
        paint.text(line, words, color);
        width = size.width;
    });
    width
}

/// How wide one line would be.
pub fn width_of(paint: &mut Painter, words: &str, letters: Type) -> f32 {
    let mut width = 0.0;
    letters.set(paint, |paint| width = paint.text_size(words).width);
    width
}

/// Writes one line and ends it with dots where the room does.
pub fn write_within(paint: &mut Painter, room: Area, words: &str, letters: Type, color: Color) {
    let place = Point::new(room.x, room.center().y);
    let fits = |paint: &mut Painter, words: &str| width_of(paint, words, letters) <= room.width;
    if fits(paint, words) {
        write(paint, place, words, letters, color, Side::Left);
        return;
    }
    let ends = words.char_indices().map(|(end, _)| end).rev();
    let shorter = ends
        .map(|end| format!("{}...", words[..end].trim_end()))
        .find(|shorter| fits(paint, shorter));
    if let Some(shorter) = shorter {
        write(paint, place, &shorter, letters, color, Side::Left);
    }
}

/// A look that shows keyboard focus on its inside, for rows that touch their neighbors.
pub struct Inside<F>(pub F);

impl<F: Fn(&mut Painter, &State) + 'static> Look for Inside<F> {
    fn draw(&self, paint: &mut Painter, state: &State) {
        (self.0)(paint, state);
        if state.focused {
            paint.outline(state.area, 2.0, 4.0, PAPER);
            paint.outline(state.area, 2.0, 2.0, MAGENTA);
        }
    }

    fn draws_focus(&self) -> bool {
        true
    }
}

const ROW: f32 = 25.0;
const NAME_WIDTH: f32 = 84.0;
const INSIDE: f32 = 12.0;

/// The background of something in a panel that reacts to the mouse.
pub fn wash(state: &State) -> Color {
    INK.alpha(0.06 * state.hover_amount + 0.07 * state.press_amount)
}

/// A number that is changed by dragging across it, or with the arrow keys.
pub struct Dragged {
    pub name: &'static str,
    pub unit: &'static str,
    pub range: (f32, f32),
    /// How much one pixel changes.
    pub pace: f32,
    pub decimals: usize,
}

impl Dragged {
    /// Returns whether it is held.
    pub fn show(&self, ui: &mut Ui, value: &mut f32) -> bool {
        let (low, high) = self.range;
        let mut row = ui
            .custom(Role::Slider, self.name)
            .size(Length::Fill(1.0), ROW);
        let across = row.dragged_across();
        if across != 0.0 {
            *value = (*value + across * self.pace).clamp(low, high);
        }
        let held = row.held_at().is_some();
        let shown = format!("{:.*} {}", self.decimals, *value, self.unit);
        let mut same = *value;
        let row = row.value(&mut same, low..=high);
        if same != *value {
            *value = same;
        }
        let name = self.name;
        row.draw(Inside(move |paint: &mut Painter, row: &State| {
            fact_row(paint, row, name);
            let place = Point::new(row.area.x + INSIDE + NAME_WIDTH, row.area.center().y);
            let color = INK.mix(MAGENTA, row.press_amount);
            let width = write(
                paint,
                place,
                &shown,
                Type::new(BODY, NORMAL),
                color,
                Side::Left,
            );
            // Two small arrows say that this one is dragged and not typed.
            let lit = row.hover_amount.max(row.press_amount);
            let arrows = Point::new(place.x + width + 12.0, place.y);
            for side in [-1.0, 1.0] {
                let tip = Point::new(arrows.x + side * (5.0 + lit), arrows.y);
                let color = QUIET.mix(MAGENTA, lit);
                for up in [-1.0, 1.0] {
                    let end = Point::new(tip.x - side * 3.0, tip.y + up * 3.0);
                    paint.line(tip, end, 1.2, color);
                }
            }
        }));
        held
    }
}

fn fact_row(paint: &mut Painter, row: &State, name: &str) {
    paint.rect(row.area, wash(row));
    let place = Point::new(row.area.x + INSIDE, row.area.center().y);
    write(
        paint,
        place,
        name,
        Type::new(BODY, NORMAL),
        QUIET,
        Side::Left,
    );
}

/// A line of a panel that only tells something.
pub fn fact(ui: &mut Ui, name: &'static str, words: String, color: Color) {
    ui.custom(Role::Text, format!("{name}: {words}"))
        .size(Length::Fill(1.0), ROW)
        .draw(move |paint: &mut Painter, row: &State| {
            fact_row(paint, row, name);
            let place = Point::new(row.area.x + INSIDE + NAME_WIDTH, row.area.center().y);
            let letters = Type::new(BODY, NORMAL);
            write(paint, place, &words, letters, color, Side::Left);
        });
}

/// A few words of which one is picked. Returns the number of the one that was clicked.
pub fn choice(ui: &mut Ui, name: &'static str, words: &[&'static str], picked: usize) -> usize {
    let mut result = picked;
    ui.row(|ui| {
        ui.custom(Role::Text, name)
            .size(INSIDE + NAME_WIDTH - 6.0, ROW)
            .draw(move |paint: &mut Painter, row: &State| fact_row(paint, row, name));
        for (index, &word) in words.iter().enumerate() {
            let is_picked = index == picked;
            let button = ui
                .custom(Role::Button, word)
                .size(word.len() as f32 * 6.0 + 14.0, ROW - 4.0);
            if button.clicked() {
                result = index;
            }
            button.draw(move |paint: &mut Painter, button: &State| {
                paint.rounded(button.area, 2.0, wash(button));
                let weight = if is_picked { SEMIBOLD } else { NORMAL };
                let color = if is_picked {
                    INK
                } else {
                    QUIET.mix(INK, button.hover_amount)
                };
                let middle = button.area.center();
                write(
                    paint,
                    middle,
                    word,
                    Type::new(BODY, weight),
                    color,
                    Side::Middle,
                );
                if is_picked {
                    let line = Area::new(
                        button.area.x + 6.0,
                        button.area.bottom() - 2.0,
                        button.area.width - 12.0,
                        2.0,
                    );
                    paint.rect(line, MAGENTA);
                }
            });
        }
    })
    .gap(0.0)
    .width(Length::Fill(1.0));
    result
}

/// The style of a text field in a panel.
pub fn field_style() -> Style {
    Style::new()
        .fill(PAPER)
        .border(1.0, LINE)
        .radius(2.0)
        .padding(7.0, 4.0)
        .hovered(|style| style.border(1.0, QUIET))
}

/// The heading of a panel, with a line above it.
pub fn heading(ui: &mut Ui, words: String, aside: String) {
    ui.custom(Role::Heading, &words)
        .size(Length::Fill(1.0), 32.0)
        .draw(move |paint: &mut Painter, row: &State| {
            let middle = row.area.center().y;
            let letters = Type::new(15.0, SEMIBOLD);
            let left = Point::new(row.area.x + INSIDE, middle);
            write(paint, left, &words, letters, INK, Side::Left);
            let right = Point::new(row.area.right() - INSIDE, middle + 0.5);
            write(
                paint,
                right,
                &aside,
                Type::new(SMALL, NORMAL),
                QUIET,
                Side::Right,
            );
        });
}
