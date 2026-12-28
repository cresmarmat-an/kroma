//! The buttons of a title bar, for apps that draw their own.

use kroma_core::color::{WHITE, rgb};
use kroma_core::geometry::{Area, Point};
use kroma_core::layout::{BoxLayout, Direction};
use kroma_core::look::State;
use kroma_core::paint::Painter;
use kroma_core::path::{Path, Stroke};
use kroma_core::semantics::Role;
use kroma_core::style::Style;

use super::Container;
use crate::Ui;

const WIDTH: f32 = 40.0;
const HEIGHT: f32 = 28.0;
/// Half the size of the sign on a button, and how thick its lines are.
const REACH: f32 = 5.0;
const LINE: f32 = 1.2;
/// How far the back window sticks out of the sign for putting the window back.
const BEHIND: f32 = 2.5;

#[derive(Clone, Copy)]
enum Sign {
    Minimize,
    Maximize,
    Restore,
    Close,
}

impl<'b> Ui<'_, 'b> {
    /**
        Adds the three buttons that minimize, maximize and close the window. Closing goes through
        [`Ui::close_asked`], as with the system's own button.
    */
    pub fn window_buttons(&mut self) -> Container<'_, 'b> {
        let layout = BoxLayout {
            direction: Direction::Row,
            ..BoxLayout::default()
        };
        self.container("window_buttons", layout, Style::new(), |ui| {
            if ui.window_button("Minimize", Sign::Minimize) {
                ui.minimize_window();
            }
            let is_large = ui.is_maximized();
            let (label, sign) = if is_large {
                ("Restore", Sign::Restore)
            } else {
                ("Maximize", Sign::Maximize)
            };
            if ui.key("maximize").window_button(label, sign) {
                ui.set_maximized(!is_large);
            }
            if ui.window_button("Close", Sign::Close) {
                ui.builder.ask_to_close();
            }
        })
    }

    fn window_button(&mut self, label: &str, sign: Sign) -> bool {
        let button = self.custom(Role::Button, label).size(WIDTH, HEIGHT);
        let look = move |paint: &mut Painter, state: &State| draw(paint, state, sign);
        button.draw(look).clicked()
    }
}

fn draw(paint: &mut Painter, state: &State, sign: Sign) {
    let theme = state.theme;
    let lit = 0.1 * state.hover_amount + 0.08 * state.press_amount;
    let (behind, color) = if matches!(sign, Sign::Close) {
        let red = rgb(0xC42B1C).alpha(state.hover_amount * (1.0 - 0.2 * state.press_amount));
        (red, theme.text.mix(WHITE, state.hover_amount))
    } else {
        (theme.text.alpha(lit), theme.text)
    };
    paint.rounded(state.area, theme.radius * 0.7, behind);
    let middle = state.area.center();
    // Lines that lie on whole pixels stay sharp.
    let middle = Point::new(middle.x.floor() + 0.5, middle.y.floor() + 0.5);
    let at = |x: f32, y: f32| Point::new(middle.x + x, middle.y + y);
    let stroke = || Stroke::new(LINE);
    let square = |x: f32, y: f32, size: f32| {
        Path::rounded(Area::new(middle.x + x, middle.y + y, size, size), [1.5; 4])
    };
    match sign {
        Sign::Minimize => {
            let line = Path::new().move_to(at(-REACH, 0.0)).line_to(at(REACH, 0.0));
            paint.stroke(&line, stroke(), color);
        }
        Sign::Maximize => paint.stroke(&square(-REACH, -REACH, REACH * 2.0), stroke(), color),
        Sign::Restore => {
            let size = REACH * 2.0 - BEHIND;
            paint.stroke(&square(-REACH, -REACH + BEHIND, size), stroke(), color);
            let back = Path::new()
                .move_to(at(-REACH + BEHIND, -REACH))
                .line_to(at(REACH, -REACH))
                .line_to(at(REACH, REACH - BEHIND));
            paint.stroke(&back, stroke(), color);
        }
        Sign::Close => {
            for side in [-1.0, 1.0] {
                let line = Path::new()
                    .move_to(at(-REACH * side, -REACH))
                    .line_to(at(REACH * side, REACH));
                paint.stroke(&line, stroke(), color);
            }
        }
    }
}
