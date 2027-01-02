//! Rows of the same kind of thing, in columns that can be sorted and resized.

use std::rc::Rc;

use kroma_core::cursor::Cursor;
use kroma_core::element::Element;
use kroma_core::geometry::{Area, Insets, Point};
use kroma_core::input::Sense;
use kroma_core::layout::{Align, BoxLayout, Direction, Justify, Length};
use kroma_core::look::{Look, State};
use kroma_core::paint::{Painter, TextPlace};
use kroma_core::semantics::Role;
use kroma_core::style::Style;

use super::Container;
use super::menu::arrow;
use super::split::edge_style;
use crate::Ui;

const ROW_HEIGHT: f32 = 30.0;
const HEAD_HEIGHT: f32 = 32.0;
const CELL_PADDING: f32 = 10.0;
/// No column gets narrower than this.
const NARROWEST: f32 = 32.0;
/// The mouse can take the edge of a column this close to it.
const GRIP: f32 = 8.0;
const ARROW: f32 = 16.0;
/// The handle that scrolls lies over the last column, which leaves this much room for it.
const BAR: f32 = 6.0;
/// An arrow key moves the edge of a column this far.
const STEP: f32 = 16.0;

/// One column of a [`Table`].
#[derive(Clone, Debug)]
pub struct Column {
    title: Rc<str>,
    width: Length,
    at_end: bool,
}

impl Column {
    /// A column that shares the room that is left with others like it.
    pub fn new(title: impl AsRef<str>) -> Self {
        Self {
            title: title.as_ref().into(),
            width: Length::Fill(1.0),
            at_end: false,
        }
    }

    /// Sets how wide it starts out, in logical pixels. The user can still change it.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width.into();
        self
    }

    /// Puts what is in it at its right edge, as suits numbers.
    pub fn at_end(mut self) -> Self {
        self.at_end = true;
        self
    }
}

/// What a table is sorted by.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Sorted {
    /// The column, counted from 0.
    pub column: usize,
    /// Whether the largest comes first.
    pub backwards: bool,
}

/// The columns of a table, and what the user did to it. Your app keeps it, and hands it to
/// [`Ui::table`].
#[derive(Clone, Debug)]
pub struct Table {
    columns: Vec<Column>,
    picked: Option<usize>,
    opened: Option<usize>,
    sorted: Option<Sorted>,
    row_height: f32,
    /// Whether the app picked a row that has to be scrolled into view.
    follows: bool,
}

impl Table {
    /// A table with these columns.
    pub fn new(columns: impl IntoIterator<Item = Column>) -> Self {
        Self {
            columns: columns.into_iter().collect(),
            picked: None,
            opened: None,
            sorted: None,
            row_height: ROW_HEIGHT,
            follows: false,
        }
    }

    /// Sets the height of every row, in logical pixels.
    pub fn row_height(mut self, height: f32) -> Self {
        self.row_height = height.max(1.0);
        self
    }

    /// The row the user picked.
    pub fn picked(&self) -> Option<usize> {
        self.picked
    }

    /// Picks a row, or none, and scrolls to it if it is another one.
    pub fn pick(&mut self, row: Option<usize>) {
        self.follows |= row.is_some() && row != self.picked;
        self.picked = row;
    }

    /// The row that was just clicked twice, or opened with Enter.
    pub fn opened(&self) -> Option<usize> {
        self.opened
    }

    /**
        What the user wants it sorted by. Your app does the sorting, because only it knows how.
        When this changes, nothing is picked any more, since the rows are about to move.
    */
    pub fn sorted(&self) -> Option<Sorted> {
        self.sorted
    }

    /// Shows it as sorted by a column.
    pub fn sort_by(&mut self, sorted: Option<Sorted>) {
        self.sorted = sorted;
    }

    fn turn(&mut self, column: usize) {
        let again = self.sorted.filter(|sorted| sorted.column == column);
        self.sorted = Some(Sorted {
            column,
            backwards: again.is_some_and(|sorted| !sorted.backwards),
        });
        self.picked = None;
    }

    /// Takes in a click or a key on the rows. Returns whether another row is picked now.
    fn pick_with(&mut self, count: usize, clicked: Option<f32>, steps: f32, opens: bool) -> bool {
        let before = self.picked;
        self.picked = before.filter(|&row| row < count);
        if let Some(y) = clicked {
            self.picked = Some((y / self.row_height) as usize).filter(|&row| row < count);
        } else if steps != 0.0 && count > 0 {
            let start = self.picked.map_or(-1.0, |row| row as f32);
            // Without a picked row, up starts at the end like down starts at the beginning.
            let start = if start < 0.0 && steps < 0.0 {
                count as f32
            } else {
                start
            };
            let row = (start + steps).clamp(0.0, (count - 1) as f32);
            self.picked = Some(row as usize);
        }
        self.opened = self.picked.filter(|_| opens);
        self.picked != before
    }
}

impl<'b> Ui<'_, 'b> {
    /**
        Shows rows in columns. Only the rows on screen are asked for, one cell at a time, so it
        can have any number of them. It takes the room that is left, unless you give it a size.

        ```no_run
        use kroma::{Column, Table};

        let mut files = vec![("Harbor.txt", 1_204), ("Budget.txt", 88)];
        let mut table = Table::new([
            Column::new("Name"),
            Column::new("Size").width(90.0).at_end(),
        ]);
        kroma::run("Files", move |ui| {
            let before = table.sorted();
            ui.table("Files", &mut table, files.len(), |ui, row, column| {
                match column {
                    0 => ui.text(files[row].0),
                    _ => ui.text(files[row].1.to_string()),
                };
            });
            if let Some(sorted) = table.sorted().filter(|_| table.sorted() != before) {
                match sorted.column {
                    0 => files.sort_by_key(|file| file.0),
                    _ => files.sort_by_key(|file| file.1),
                }
                if sorted.backwards {
                    files.reverse();
                }
            }
        });
        ```
    */
    pub fn table(
        &mut self,
        label: impl AsRef<str>,
        table: &mut Table,
        count: usize,
        mut cell: impl FnMut(&mut Ui, usize, usize),
    ) -> Container<'_, 'b> {
        let theme = self.theme();
        let whole = Element {
            layout: BoxLayout {
                align: Align::Stretch,
                width: Length::Fill(1.0),
                height: Length::Fill(1.0),
                padding: Insets::all(1.0),
                ..BoxLayout::default()
            },
            style: Style::new()
                .fill(theme.surface)
                .border(1.0, theme.outline)
                .radius(theme.radius),
            clips: true,
            ..Element::new("table", Role::Table, label.as_ref())
        };
        let element = self.builder.nest(whole, |builder| {
            let mut ui = Ui { builder };
            ui.table_head(table);
            if ui.table_body(table, count, &mut cell) {
                ui.keyboard_frame();
            }
        });
        Container {
            builder: self.builder,
            element,
        }
    }

    /// Draws around the whole table, on top of everything in it, that the keyboard is there.
    fn keyboard_frame(&mut self) {
        let layout = BoxLayout {
            place: Some(Point::default()),
            width: Length::Fill(1.0),
            height: Length::Fill(1.0),
            ..BoxLayout::default()
        };
        let look = |paint: &mut Painter, state: &State| {
            let theme = state.theme;
            paint.outline(state.area, theme.radius, 2.0, theme.accent);
        };
        self.builder.add(Element {
            layout,
            look: Rc::new(look),
            ..Element::new("keyboard_frame", Role::Group, "")
        });
    }

    fn table_head(&mut self, table: &mut Table) {
        let theme = self.theme();
        let outline = theme.outline;
        let layout = BoxLayout {
            direction: Direction::Row,
            align: Align::Stretch,
            width: Length::Fill(1.0),
            height: HEAD_HEIGHT.into(),
            ..BoxLayout::default()
        };
        let line_below = move |paint: &mut Painter, state: &State| {
            let line = Area {
                y: state.area.bottom() - 1.0,
                height: 1.0,
                ..state.area
            };
            paint.rect(line, outline);
        };
        let head = Element {
            layout,
            look: Rc::new(line_below),
            ..Element::new("table_head", Role::Row, "")
        };
        let last = table.columns.len().saturating_sub(1);
        let fills = |column: &Column| matches!(column.width, Length::Fill(_));
        // Next to the table's own edge, another one would only be in the way.
        let is_full = table.columns.iter().any(fills);
        let mut turned = None;
        self.builder.nest(head, |builder| {
            let mut ui = Ui { builder };
            for index in 0..table.columns.len() {
                let sorted = table.sorted.filter(|sorted| sorted.column == index);
                let has_edge = index != last || !is_full;
                if ui.column_head(&mut table.columns[index], sorted, has_edge) {
                    turned = Some(index);
                }
            }
        });
        if let Some(column) = turned {
            table.turn(column);
        }
    }

    /// The title of a column and its edge. Returns whether the title was clicked.
    fn column_head(&mut self, column: &mut Column, sorted: Option<Sorted>, has_edge: bool) -> bool {
        let theme = self.theme();
        let style = Style::new()
            .text(theme.text_quiet)
            .font_weight(550.0)
            .hovered(|style| style.fill(theme.text.alpha(0.06)))
            .pressed(|style| style.fill(theme.text.alpha(0.12)));
        let at_end = column.at_end;
        let title = Element {
            layout: BoxLayout {
                width: Length::Fill(1.0),
                height: Length::Fill(1.0),
                padding: Insets {
                    left: CELL_PADDING,
                    right: CELL_PADDING + if has_edge { -GRIP } else { BAR },
                    ..Insets::default()
                },
                ..BoxLayout::default()
            },
            style,
            look: Rc::new(move |paint: &mut Painter, state: &State| {
                title_look(paint, state, at_end, sorted);
            }),
            sense: Sense::Click,
            on: sorted.map(|_| true),
            ..Element::new("column_title", Role::ColumnHeader, &column.title)
        };
        let both = BoxLayout {
            direction: Direction::Row,
            align: Align::Stretch,
            width: column.width,
            ..BoxLayout::default()
        };
        let (mut clicked, mut dragged) = (false, 0.0);
        let cell = self.container("column_head", both, Style::new(), |ui| {
            let title = ui.builder.add(title);
            clicked = ui.builder.interaction(title).clicks > 0;
            if has_edge {
                dragged = ui.column_edge();
            }
        });
        let width = cell.builder.last_area(cell.element).map(|area| area.width);
        if let Some(width) = width.filter(|_| dragged != 0.0) {
            column.width = (width + dragged).max(NARROWEST).into();
        }
        clicked
    }

    /// The right edge of a column. Returns how far it was dragged.
    fn column_edge(&mut self) -> f32 {
        let look = |paint: &mut Painter, state: &State| {
            let lit = state.hover_amount.max(state.press_amount);
            let inset = 7.0 * (1.0 - lit);
            let line = Area::new(
                state.area.right() - 1.0 - lit,
                state.area.y + inset,
                1.0 + lit,
                state.area.height - inset * 2.0,
            );
            paint.rounded(line, 0.0, state.style.fill.clone());
        };
        let element = self.builder.add(Element {
            layout: BoxLayout {
                width: GRIP.into(),
                height: Length::Fill(1.0),
                ..BoxLayout::default()
            },
            style: edge_style(self.theme()),
            look: Rc::new(look),
            sense: Sense::Drag,
            cursor: Some(Cursor::ResizeAcross),
            ..Element::new("column_edge", Role::Separator, "Edge of the column")
        });
        let interaction = self.builder.interaction(element);
        interaction.dragged.x + interaction.steps * STEP
    }

    /// The rows. Returns whether the keyboard is on them and has to show.
    fn table_body(
        &mut self,
        table: &mut Table,
        count: usize,
        cell: &mut dyn FnMut(&mut Ui, usize, usize),
    ) -> bool {
        let height = table.row_height;
        let (mut has_keyboard, mut moved) = (false, false);
        let body = self.scroll(|ui| {
            let (from, to) = ui.builder.visible_stretch();
            let first = (from / height).floor().max(0.0) as usize;
            let last = ((to / height).ceil().max(0.0) as usize).min(count);
            let rows = Element {
                layout: BoxLayout {
                    width: Length::Fill(1.0),
                    height: (height * count as f32).into(),
                    ..BoxLayout::default()
                },
                sense: Sense::Rows,
                ..Element::new("table_rows", Role::Group, "Rows")
            };
            let (columns, picked) = (&table.columns, table.picked);
            let rows = ui.builder.nest(rows, |builder| {
                let mut ui = Ui { builder };
                for index in first..last {
                    let is_picked = picked == Some(index);
                    let place = (height * index as f32, height);
                    ui.key(index)
                        .table_row(columns, place, is_picked, |ui, column| {
                            cell(ui, index, column);
                        });
                }
            });
            let interaction = ui.builder.interaction(rows);
            let clicked = interaction.at.map(|at| at.y);
            // The first and the last row are as far away as a step can go.
            let steps = interaction.set.unwrap_or(interaction.steps);
            moved = table.pick_with(count, clicked, steps, interaction.double);
            let under = ui.builder.hovered_at(rows);
            let lit = under.map(|at| (at.y / height).floor() * height);
            ui.builder.redraw_with(rows, Rc::new(Rows { lit, height }));
            has_keyboard = ui.builder.is_focused(rows) && ui.builder.shows_focus();
        });
        let body = body.gap(0.0).padding(0.0);
        let follows = std::mem::take(&mut table.follows) || moved;
        if let Some(row) = table.picked.filter(|_| follows) {
            let top = row as f32 * height;
            body.show(top..top + height);
        }
        has_keyboard
    }

    fn table_row(
        &mut self,
        columns: &[Column],
        (top, height): (f32, f32),
        picked: bool,
        mut cell: impl FnMut(&mut Ui, usize),
    ) {
        let look = move |paint: &mut Painter, state: &State| {
            let theme = state.theme;
            if state.on {
                paint.rect(state.area, theme.accent.alpha(0.24));
            }
            let line = Area {
                y: state.area.bottom() - 1.0,
                height: 1.0,
                ..state.area
            };
            paint.rect(line, theme.outline.alpha(0.5));
        };
        let row = Element {
            layout: BoxLayout {
                direction: Direction::Row,
                align: Align::Stretch,
                place: Some(Point::new(0.0, top)),
                width: Length::Fill(1.0),
                height: height.into(),
                ..BoxLayout::default()
            },
            look: Rc::new(look),
            on: Some(picked),
            ..Element::new("table_row", Role::Row, "")
        };
        self.builder.nest(row, |builder| {
            let ui = Ui { builder };
            let last = columns.len().saturating_sub(1);
            for (index, column) in columns.iter().enumerate() {
                let layout = BoxLayout {
                    direction: Direction::Row,
                    align: Align::Center,
                    justify: if column.at_end {
                        Justify::End
                    } else {
                        Justify::Start
                    },
                    width: column.width,
                    padding: Insets {
                        left: CELL_PADDING,
                        right: CELL_PADDING + if index == last { BAR } else { 0.0 },
                        ..Insets::default()
                    },
                    ..BoxLayout::default()
                };
                let content = Element {
                    layout,
                    clips: true,
                    ..Element::new("table_cell", Role::Cell, "")
                };
                ui.builder.nest(content, |builder| {
                    builder.on_one_line(|builder| cell(&mut Ui { builder }, index));
                });
            }
        });
    }
}

/// Lights up the row under the mouse. The table around the rows shows where the keyboard is.
struct Rows {
    /// The upper edge of the row, from the top of all of them.
    lit: Option<f32>,
    height: f32,
}

impl Look for Rows {
    fn draw(&self, paint: &mut Painter, state: &State) {
        if let Some(top) = self.lit {
            let row = Area {
                y: state.area.y + top,
                height: self.height,
                ..state.area
            };
            paint.rect(row, state.theme.text.alpha(0.05));
        }
    }

    fn draws_focus(&self) -> bool {
        true
    }
}

fn title_look(paint: &mut Painter, state: &State, at_end: bool, sorted: Option<Sorted>) {
    paint.panel(state.area, state.style);
    let inside = state.content();
    let color = state
        .style
        .text
        .mix(state.theme.text, if sorted.is_some() { 1.0 } else { 0.0 });
    let words = paint.text_size(state.label);
    let sign = if sorted.is_some() { ARROW } else { 0.0 };
    let left = if at_end {
        (inside.right() - words.width).max(inside.x)
    } else {
        inside.x
    };
    let place = Area::new(
        left,
        inside.center().y - words.height / 2.0,
        words.width,
        words.height,
    );
    paint.text_at(place, state.label, color, TextPlace::Start);
    if let Some(sorted) = sorted {
        let middle = if at_end {
            left - sign / 2.0
        } else {
            left + words.width + sign / 2.0
        };
        let turned = if sorted.backwards { 0.0 } else { 180.0 };
        arrow(paint, Point::new(middle, inside.center().y), turned, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> Table {
        Table::new([Column::new("Name"), Column::new("Size")]).row_height(20.0)
    }

    #[test]
    fn clicks_and_keys_pick_rows_that_are_there() {
        let mut table = table();
        assert!(table.pick_with(3, Some(45.0), 0.0, false));
        assert_eq!(table.picked(), Some(2));
        for (steps, row) in [(1.0, 2), (-1.0, 1), (f32::NEG_INFINITY, 0), (10.0, 2)] {
            table.pick_with(3, None, steps, false);
            assert_eq!(table.picked(), Some(row));
        }
        // The rows went away.
        assert!(table.pick_with(0, None, 1.0, true));
        assert_eq!((table.picked(), table.opened()), (None, None));
        table.pick_with(3, None, -1.0, true);
        assert_eq!((table.picked(), table.opened()), (Some(2), Some(2)));
    }

    #[test]
    fn a_title_turns_the_order_around() {
        let mut table = table();
        table.pick(Some(1));
        for (column, backwards) in [(1, false), (1, true), (1, false), (0, false)] {
            table.turn(column);
            assert_eq!(table.sorted(), Some(Sorted { column, backwards }));
        }
        assert_eq!(table.picked(), None);
    }
}
