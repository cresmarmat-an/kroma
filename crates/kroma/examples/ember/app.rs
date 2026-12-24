//! What the editor knows, and where its panels are.

use std::time::{Duration, Instant};

use kroma::{Length, Size, Ui};

use crate::effect::{Effect, PRESETS, Parts};
use crate::graph::Graph;
use crate::timeline::Tracks;
use crate::{bar, inspector, library, timeline};

pub const SIZE: Size = Size::new(1280.0, 800.0);
/// The effect starts over after this many seconds.
pub const LENGTH: f32 = 4.0;

const BAR: f32 = 44.0;
const LIBRARY: f32 = 228.0;
const INSPECTOR: f32 = 268.0;
const TIMELINE: f32 = 178.0;
/// Sixty pictures a second while the effect plays, and none while it doesn't.
const BETWEEN_FRAMES: Duration = Duration::from_millis(16);

/// What the timeline says about the picture in the output.
#[derive(Clone, Copy)]
pub struct Moment {
    pub time: f32,
    pub strength: Parts<f32>,
}

pub struct Ember {
    pub effect: Effect,
    pub name: String,
    pub preset: usize,
    /// Which of the effect's four colors the wheel changes.
    pub age: usize,
    pub search: String,
    pub graph: Graph,
    pub tracks: Tracks,
    pub time: f32,
    pub exported: bool,
    /// When the last picture of a playing effect was made.
    playing: Option<Instant>,
}

impl Default for Ember {
    fn default() -> Self {
        Self {
            effect: PRESETS[0].effect(),
            name: PRESETS[0].name.to_owned(),
            preset: 0,
            age: 1,
            search: String::new(),
            graph: Graph::default(),
            tracks: Tracks::default(),
            time: 1.62,
            exported: false,
            playing: None,
        }
    }
}

impl Ember {
    pub fn show(&mut self, ui: &mut Ui) {
        self.play_on(ui);
        let moment = Moment {
            time: self.time,
            strength: self.tracks.strength_at(self.time, self.effect.parts),
        };
        ui.column(|ui| {
            ui.row(|ui| bar::bar(ui, self))
                .width(Length::Fill(1.0))
                .height(BAR);
            ui.row(|ui| {
                ui.column(|ui| library::library(ui, self))
                    .gap(0.0)
                    .width(LIBRARY)
                    .height(Length::Fill(1.0));
                ui.column(|ui| {
                    ui.column(|ui| self.graph.show(ui, &self.effect, moment))
                        .width(Length::Fill(1.0))
                        .height(Length::Fill(1.0))
                        .clip();
                    ui.column(|ui| timeline::timeline(ui, self))
                        .width(Length::Fill(1.0))
                        .height(TIMELINE);
                })
                .gap(1.0)
                .width(Length::Fill(1.0))
                .height(Length::Fill(1.0));
                ui.column(|ui| inspector::inspector(ui, self))
                    .gap(0.0)
                    .width(INSPECTOR)
                    .height(Length::Fill(1.0));
            })
            .gap(1.0)
            .width(Length::Fill(1.0))
            .height(Length::Fill(1.0));
        })
        .gap(1.0)
        .width(Length::Fill(1.0))
        .height(Length::Fill(1.0));
    }

    pub fn is_playing(&self) -> bool {
        self.playing.is_some()
    }

    pub fn play_or_pause(&mut self) {
        self.playing = match self.playing {
            Some(_) => None,
            None => Some(Instant::now()),
        };
    }

    pub fn choose(&mut self, preset: usize) {
        self.preset = preset;
        self.name = PRESETS[preset].name.to_owned();
        self.effect = PRESETS[preset].effect();
        self.exported = false;
    }

    fn play_on(&mut self, ui: &mut Ui) {
        if let Some(last) = &mut self.playing {
            let now = Instant::now();
            self.time = (self.time + (now - *last).as_secs_f32()) % LENGTH;
            *last = now;
            ui.wake_after(BETWEEN_FRAMES);
        }
    }
}
