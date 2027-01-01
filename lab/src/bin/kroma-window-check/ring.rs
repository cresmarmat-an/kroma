//! A ring of glass: a see-through window without a frame that stays in front.

use kroma::{Area, Color, Painter, Path, Point, Role, Shadow, State, Ui, WHITE, Window, rgb};

use crate::questions::Answer;
use crate::{BLUE, INK};

const SIDE: f32 = 190.0;
const OUTER: f32 = 76.0;
const INNER: f32 = 34.0;
const MIDDLE: Point = Point::new(SIDE / 2.0, SIDE / 2.0 - 4.0);
/// Where it opens, beside the first window.
const START: Point = Point::new(720.0, 200.0);
const GLASS: Color = rgb(0x2f8fd0);

const STRIPES: [Color; 4] = [rgb(0xd9482b), rgb(0xf2b632), rgb(0xffffff), INK];
const STRIPE: f32 = 18.0;

#[derive(Default)]
pub struct Ring {
    /// What Kroma says about seeing through it, once it is open.
    works: Option<bool>,
}

impl Ring {
    pub fn verdict(&self) -> &'static str {
        match self.works {
            Some(true) => "yes",
            Some(false) => "no",
            None => "the ring never opened",
        }
    }

    pub fn show(&mut self, ui: &mut Ui, shows: bool) {
        let window = Window::new("Kroma window check, the ring")
            .size(SIDE, SIDE)
            .position(START.x, START.y)
            .resizable(false)
            .decorations(false)
            .transparent(true)
            .click_through_gaps(true)
            .on_top(true)
            .in_taskbar(false)
            .focused(false);
        // It is hidden and not closed, so it comes back where the user left it.
        let mut is_open = true;
        ui.window(window, &mut is_open, |ui| {
            ui.set_window_visible(shows);
            self.works = Some(ui.is_see_through());
            ui.margin(0.0);
            let control = ui
                .custom(Role::Image, "A ring of blue glass")
                .size(SIDE, SIDE)
                .movable();
            let moved = control.moved();
            control.draw(draw).form(form());
            if moved != Point::default() {
                ui.start_window_drag();
            }
        });
    }
}

fn form() -> Path {
    Path::circle(MIDDLE, OUTER).hole(&Path::circle(MIDDLE, INNER))
}

fn draw(paint: &mut Painter, state: &State) {
    let form = form();
    paint.shadow_of(
        &form,
        Shadow {
            color: INK.alpha(0.5),
            drop: 5.0,
            blur: 16.0,
        },
    );
    paint.fill(&form, GLASS.alpha(0.5 + 0.12 * state.hover_amount));
    for (radius, color) in [(OUTER, BLUE), (INNER, BLUE)] {
        paint.stroke(&Path::circle(MIDDLE, radius), 2.0, color);
    }
    let light = Path::arc(MIDDLE, f32::midpoint(OUTER, INNER) + 12.0, 200.0, 60.0);
    paint.stroke(&light, 5.0, WHITE.alpha(0.55));
}

/// Something with strong edges, to look at through the glass.
pub fn stripes(ui: &mut Ui) {
    ui.custom(Role::Image, "Stripes").size(300.0, 110.0).draw(
        |paint: &mut Painter, state: &State| {
            let area = state.area;
            let count = (area.width / STRIPE).ceil() as usize;
            paint.clipped(area, 6.0, |paint| {
                for index in 0..count {
                    let stripe = Area {
                        x: area.x + index as f32 * STRIPE,
                        width: STRIPE,
                        ..area
                    };
                    paint.rect(stripe, STRIPES[index % STRIPES.len()]);
                }
            });
        },
    );
}

/// A button for the hole. A click on it answers the question by itself.
pub fn target(ui: &mut Ui) -> Option<Answer> {
    let is_hit = ui.button("Hit").width(64.0).height(40.0).clicked();
    is_hit.then_some(Answer::Yes)
}
