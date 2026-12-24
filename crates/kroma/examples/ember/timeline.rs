//! The timeline at the bottom: one clip for each part of the effect, and the moment that shows.

use kroma::{Area, Color, Fill, Length, Painter, Path, Point, Role, State, Style, TextPlace, Ui};

use crate::app::{Ember, LENGTH};
use crate::colors::{COLORS, CURVES, EDGE, EMBER, FORCES, NUMBERS, PANEL, QUIET, RAISED, TEXT};
use crate::effect::Parts;
use crate::parts::{Icon, SMALL, icon_button};

const NAMES: f32 = 122.0;
const RULER: f32 = 26.0;
const TRACK: f32 = 34.0;
/// The width of the part with the clips, which is the window without the panels beside it.
const SIDES: f32 = 228.0 + 268.0 + 2.0 + NAMES + 14.0;
/// Seconds that a part takes to appear at the start of its clip, and to go at the end.
const FADE: f32 = 0.35;

struct Track {
    name: &'static str,
    color: Color,
    start: f32,
    length: f32,
    /// Moments that something changes, as shares of the clip.
    keys: &'static [f32],
}

pub struct Tracks([Track; 4]);

impl Default for Tracks {
    fn default() -> Self {
        let track = |name, color, start, length, keys| Track {
            name,
            color,
            start,
            length,
            keys,
        };
        Self([
            track("Flame", COLORS, 0.0, 3.4, &[0.06, 0.34, 0.62, 0.94]),
            track("Sparks", CURVES, 0.55, 2.3, &[0.1, 0.5, 0.9]),
            track("Smoke", FORCES, 1.1, 2.9, &[0.08, 0.72]),
            track("Light", NUMBERS, 0.2, 3.1, &[0.05, 0.25, 0.5, 0.75, 0.95]),
        ])
    }
}

impl Tracks {
    /// How strongly each part shows at a moment: not at all outside its clip, and fading in
    /// and out at its ends.
    pub fn strength_at(&self, time: f32, on: Parts<bool>) -> Parts<f32> {
        let strength = |track: &Track, on: bool| {
            let inside = (time - track.start).min(track.start + track.length - time);
            if on {
                (inside / FADE).clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        let [flame, sparks, smoke, light] = &self.0;
        Parts {
            flame: strength(flame, on.flame),
            sparks: strength(sparks, on.sparks),
            smoke: strength(smoke, on.smoke),
            light: strength(light, on.light),
        }
    }
}

pub fn timeline(ui: &mut Ui, ember: &mut Ember) {
    let width = (ui.window_size().width - SIDES).max(1.0);
    let second = width / LENGTH;
    ui.column(|ui| {
        ui.at(0.0, 0.0, |ui| ruler(ui, ember, width));
        let Parts {
            flame,
            sparks,
            smoke,
            light,
        } = &mut ember.effect.parts;
        let parts = [flame, sparks, smoke, light];
        for (index, (track, on)) in ember.tracks.0.iter_mut().zip(parts).enumerate() {
            let top = RULER + index as f32 * TRACK;
            ui.key(index).at(0.0, top, |ui| {
                ui.row(|ui| {
                    if icon_button(ui, track.name, Icon::Eye, *on) {
                        *on = !*on;
                    }
                    let color = if *on { TEXT } else { QUIET };
                    ui.text(track.name).style(Style::new().text(color));
                })
                .gap(4.0)
                .padding(3.0);
            });
            clip(ui, track, *on, top, second);
        }
        playhead(ui, ember.time, second);
    })
    .style(Style::new().fill(PANEL))
    .width(Length::Fill(1.0))
    .height(Length::Fill(1.0));
}

/// Seconds along the top. Holding it down moves the moment that shows.
fn ruler(ui: &mut Ui, ember: &mut Ember, width: f32) {
    let mut ruler = ui
        .custom(Role::Slider, "Time")
        .size(NAMES + width, RULER)
        .value(&mut ember.time, 0.0..=LENGTH);
    if let Some(held) = ruler.held_at() {
        ember.time = ((held.x - NAMES) / width * LENGTH).clamp(0.0, LENGTH);
    }
    ruler.draw(move |paint: &mut Painter, ruler: &State| {
        const PARTS: usize = 10;
        let start = ruler.area.x + NAMES;
        paint.lettered(SMALL, 400.0, |paint| {
            for part in 0..=LENGTH as usize * PARTS {
                let x = start + part as f32 / (LENGTH * PARTS as f32) * width;
                let whole = part.is_multiple_of(PARTS);
                let height = if whole { 9.0 } else { 4.0 };
                let mark = Area::new(x, ruler.area.bottom() - height, 1.0, height);
                paint.rect(mark, if whole { QUIET } else { EDGE });
                if whole && part < LENGTH as usize * PARTS {
                    let place = Area::new(x + 5.0, ruler.area.y + 5.0, 40.0, 16.0);
                    paint.text_at(
                        place,
                        &format!("{} s", part / PARTS),
                        QUIET,
                        TextPlace::Start,
                    );
                }
            }
        });
    });
}

fn clip(ui: &mut Ui, track: &mut Track, on: bool, top: f32, second: f32) {
    let place = NAMES + track.start * second;
    ui.key(track.name).at(place, top + 3.0, |ui| {
        let clip = ui
            .custom(Role::Button, format!("{} clip", track.name))
            .size(track.length * second, TRACK - 6.0);
        let latest = LENGTH - track.length;
        track.start = (track.start + clip.dragged_across() / second).clamp(0.0, latest);
        let (color, keys) = (track.color, track.keys);
        let light = if on { 1.0 } else { 0.35 };
        clip.draw(move |paint: &mut Painter, clip: &State| {
            let area = clip.area;
            let radius = clip.theme.radius;
            paint.rounded(area, radius, RAISED);
            let from = (0.34 + 0.14 * clip.hover_amount) * light;
            let tint = Fill::gradient(color.alpha(from), color.alpha(from * 0.45), 0.0);
            paint.rounded(area, radius, tint);
            paint.outline(area, radius, 1.0, color.alpha(0.55 * light));
            for key in keys {
                let center = Point::new(area.x + key * area.width, area.center().y);
                paint.fill(
                    &Path::regular(center, 5.0, 4),
                    color.mix(kroma::WHITE, 0.35).alpha(light),
                );
            }
        });
    });
}

fn playhead(ui: &mut Ui, time: f32, second: f32) {
    let x = NAMES + time * second;
    ui.at(x - 6.0, 0.0, |ui| {
        ui.custom(Role::Image, format!("The effect at {time:.2} seconds"))
            .size(12.0, RULER + TRACK * 4.0)
            .draw(|paint: &mut Painter, head: &State| {
                let (x, top) = (head.area.center().x, head.area.y + 8.0);
                paint.rect(Area::new(x - 0.75, top, 1.5, head.area.height - 8.0), EMBER);
                let flag = Path::polygon(&[
                    Point::new(x - 6.0, top),
                    Point::new(x + 6.0, top),
                    Point::new(x + 6.0, top + 7.0),
                    Point::new(x, top + 14.0),
                    Point::new(x - 6.0, top + 7.0),
                ]);
                paint.fill(&flag, EMBER);
            });
    });
}
