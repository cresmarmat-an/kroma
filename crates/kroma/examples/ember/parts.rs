//! Small controls that several panels share.

use kroma::{Area, Color, Length, Painter, Path, Point, Role, State, Stroke, Style, TextPlace, Ui};

use crate::colors::{EDGE, EMBER, QUIET, RAISED, TEXT};

pub const SMALL: f32 = 11.0;
pub const SEMIBOLD: f32 = 600.0;

const ICON_BUTTON: f32 = 28.0;
const ICON: f32 = 14.0;
const NUMBER_HEIGHT: f32 = 28.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Icon {
    Play,
    Pause,
    Back,
    Eye,
    Search,
    Spark,
}

impl Icon {
    pub fn draw(self, paint: &mut Painter, area: Area, color: Color) {
        let at = |x: f32, y: f32| Point::new(area.x + x * area.width, area.y + y * area.height);
        let line = Stroke::new(area.width * 0.11);
        match self {
            Self::Play => {
                paint.fill(
                    &Path::polygon(&[at(0.2, 0.06), at(0.94, 0.5), at(0.2, 0.94)]),
                    color,
                );
            }
            Self::Pause => {
                for x in [0.18, 0.6] {
                    let bar = Area::new(
                        at(x, 0.0).x,
                        at(0.0, 0.08).y,
                        area.width * 0.22,
                        area.height * 0.84,
                    );
                    paint.rounded(bar, 1.0, color);
                }
            }
            Self::Back => {
                paint.fill(
                    &Path::polygon(&[at(0.92, 0.1), at(0.3, 0.5), at(0.92, 0.9)]),
                    color,
                );
                paint.line(at(0.14, 0.14), at(0.14, 0.86), area.width * 0.12, color);
            }
            Self::Eye => {
                let lid = Path::new()
                    .move_to(at(0.02, 0.5))
                    .bend_to(at(0.5, 0.02), at(0.98, 0.5))
                    .bend_to(at(0.5, 0.98), at(0.02, 0.5))
                    .close();
                paint.stroke(&lid, line, color);
                paint.circle(at(0.5, 0.5), area.width * 0.14, color);
            }
            Self::Search => {
                paint.stroke(
                    &Path::circle(at(0.42, 0.42), area.width * 0.32),
                    line,
                    color,
                );
                paint.stroke(
                    &Path::new().move_to(at(0.67, 0.67)).line_to(at(0.94, 0.94)),
                    line,
                    color,
                );
            }
            Self::Spark => {
                let spark = Path::new()
                    .move_to(at(0.5, 0.0))
                    .bend_to(at(0.56, 0.44), at(1.0, 0.5))
                    .bend_to(at(0.56, 0.56), at(0.5, 1.0))
                    .bend_to(at(0.44, 0.56), at(0.0, 0.5))
                    .bend_to(at(0.44, 0.44), at(0.5, 0.0))
                    .close();
                paint.fill(&spark, color);
            }
        }
    }
}

/// A square button with a picture instead of words. Returns whether it was clicked.
pub fn icon_button(ui: &mut Ui, label: &str, icon: Icon, lit: bool) -> bool {
    ui.custom(Role::Button, label)
        .size(ICON_BUTTON, ICON_BUTTON)
        .draw(move |paint: &mut Painter, button: &State| {
            let radius = button.theme.radius;
            let shown = 0.5 * button.hover_amount + 0.5 * button.press_amount;
            paint.rounded(button.area, radius, EDGE.alpha(shown));
            let color = if lit {
                EMBER
            } else {
                QUIET.mix(TEXT, button.hover_amount)
            };
            icon.draw(paint, button.area.shrink((ICON_BUTTON - ICON) / 2.0), color);
        })
        .clicked()
}

/// The title of a panel, or of a part of one.
pub fn title(ui: &mut Ui, words: &str) {
    ui.heading(words)
        .style(Style::new().font_size(12.0).font_weight(SEMIBOLD));
}

/// A share from 0 to 1 that is set by dragging anywhere on it, as tools for artists have it.
pub fn number(ui: &mut Ui, name: &'static str, value: &mut f32, color: Color, width: f32) {
    let bar = ui
        .custom(Role::Slider, name)
        .size(Length::Fill(1.0), NUMBER_HEIGHT);
    *value = (*value + bar.dragged_across() / width).clamp(0.0, 1.0);
    let bar = bar.value(value, 0.0..=1.0);
    let shown = *value;
    bar.draw(move |paint: &mut Painter, bar: &State| {
        let radius = bar.theme.radius;
        paint.rounded(bar.area, radius, RAISED);
        let filled = Area {
            width: bar.area.width * shown,
            ..bar.area
        };
        let light = 0.20 + 0.10 * bar.hover_amount.max(bar.press_amount);
        paint.clipped(bar.area, radius, |paint| {
            paint.rect(filled, color.alpha(light));
            paint.rect(
                Area::new(filled.right() - 2.0, filled.y, 2.0, filled.height),
                color,
            );
        });
        let words = Area::new(
            bar.area.x + 10.0,
            bar.area.y + 5.5,
            bar.area.width - 20.0,
            18.0,
        );
        paint.text_at(words, name, TEXT, TextPlace::Start);
        write_right(paint, words, &format!("{shown:.2}"), QUIET);
    });
}

/// Writes one line that ends at the right edge of an area.
pub fn write_right(paint: &mut Painter, area: Area, words: &str, color: Color) {
    let width = paint.text_size(words).width;
    let place = Area::new(area.right() - width, area.y, width + 1.0, area.height);
    paint.text_at(place, words, color, TextPlace::Start);
}
