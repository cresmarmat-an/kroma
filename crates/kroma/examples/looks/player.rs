//! What the player does. It has no sound: it only acts as if a record was on.

use std::time::Duration;

use kroma::{Look, Painter, Response, Role, Ui};

use crate::drawing;

pub struct Song {
    pub name: &'static str,
    pub by: &'static str,
    pub seconds: f32,
}

pub const SONGS: [Song; 7] = [
    song("Ferry at Six", "The Harbour Lights", 184.0),
    song("Two Left Shoes", "Marta Quill", 151.0),
    song("Kitchen Window", "Marta Quill", 203.0),
    song("Long Way to Oban", "The Harbour Lights", 266.0),
    song("Paper Umbrella", "Otis Fenn Trio", 172.0),
    song("Sunday Engine", "Otis Fenn Trio", 219.0),
    song("Lamp in the Hall", "Ines Baltar", 238.0),
];

const fn song(name: &'static str, by: &'static str, seconds: f32) -> Song {
    Song { name, by, seconds }
}

pub struct Player {
    pub song: usize,
    /// How much of the song is over, from 0 to 1.
    pub done: f32,
    pub volume: f32,
    pub is_playing: bool,
    /// All the time that something played, which moves the needles and the bars.
    beat: f32,
}

/// How far a drag turns a knob from one end to the other, in logical pixels.
const FULL_TURN: f32 = 180.0;

impl Player {
    pub fn new() -> Self {
        Self {
            song: 3,
            done: 0.31,
            volume: 0.62,
            is_playing: false,
            beat: 0.0,
        }
    }

    pub fn now(&self) -> &'static Song {
        &SONGS[self.song]
    }

    /// Minutes and seconds since the start of the song.
    pub fn clock(&self) -> (u32, u32) {
        let seconds = (self.now().seconds * self.done) as u32;
        (seconds / 60, seconds % 60)
    }

    /// How loud one part of the music is now, from 0 to 1. Part 0 is the lowest.
    pub fn loudness(&self, part: usize) -> f32 {
        if !self.is_playing {
            return 0.0;
        }
        let part = part as f32;
        let beat = 1.0 - (self.beat * 2.1 + part * 0.13).fract();
        let sway = (self.beat * (3.1 + part * 0.7) + part * 1.9).sin() * 0.5 + 0.5;
        let tune = (self.beat * 0.6 + part * 0.8).sin() * 0.5 + 0.5;
        (0.2 + 0.4 * beat * beat + 0.28 * sway + 0.12 * tune) * self.volume.sqrt()
    }

    /// Lets the song go on while it plays.
    pub fn play_on(&mut self, ui: &mut Ui) {
        if !self.is_playing {
            return;
        }
        let seconds = if ui.wants_calm() {
            // Once a second is enough for the clock, and nothing else moves then.
            ui.wake_after(Duration::from_secs(1));
            1.0
        } else {
            ui.animate()
        };
        self.beat += seconds;
        self.done += seconds / self.now().seconds;
        if self.done >= 1.0 {
            self.skip(1);
        }
    }

    fn skip(&mut self, songs: usize) {
        self.song = (self.song + songs) % SONGS.len();
        self.done = 0.0;
    }

    pub fn play_button(&mut self, ui: &mut Ui, size: (f32, f32), look: impl Look) {
        let label = if self.is_playing { "Pause" } else { "Play" };
        if ui
            .button(label)
            .look(look)
            .width(size.0)
            .height(size.1)
            .clicked()
        {
            self.is_playing = !self.is_playing;
        }
    }

    pub fn back_button(&mut self, ui: &mut Ui, size: (f32, f32), look: impl Look) {
        const RESTART: f32 = 3.0;
        let back = ui.button("Song before").look(look);
        if back.width(size.0).height(size.1).clicked() {
            // Like on every player: the first press starts the song again.
            let is_early = self.done * self.now().seconds < RESTART;
            self.skip(if is_early { SONGS.len() - 1 } else { 0 });
        }
    }

    pub fn next_button(&mut self, ui: &mut Ui, size: (f32, f32), look: impl Look) {
        let next = ui.button("Next song").look(look);
        if next.width(size.0).height(size.1).clicked() {
            self.skip(1);
        }
    }

    /// A knob that turns when it is dragged up or to the right.
    pub fn volume_knob<'a, 'b>(
        &mut self,
        ui: &'a mut Ui<'_, 'b>,
        size: (f32, f32),
        look: impl Look,
    ) -> Response<'a, 'b> {
        let knob = ui.custom(Role::Slider, "Volume").size(size.0, size.1);
        self.volume += (knob.dragged_up() + knob.dragged_across()) / FULL_TURN;
        self.volume = self.volume.clamp(0.0, 1.0);
        knob.value(&mut self.volume, 0.0..=1.0).draw(look)
    }

    /// A strip that jumps to where it is pressed.
    pub fn song_strip(&mut self, ui: &mut Ui, size: (f32, f32), look: impl Look) {
        let mut strip = ui
            .custom(Role::Slider, "Place in the song")
            .size(size.0, size.1);
        if let Some(at) = strip.held_at() {
            self.done = (at.x / size.0).clamp(0.0, 0.999);
        }
        strip.value(&mut self.done, 0.0..=0.999).draw(look);
    }

    pub fn choose(&mut self, song: usize) {
        self.song = song;
        self.done = 0.0;
        self.is_playing = true;
    }
}

/// The name of the song and who plays it, for screen readers, with a drawing of it.
pub fn title(ui: &mut Ui, player: &Player, size: (f32, f32), look: impl Look) {
    let song = player.now();
    ui.custom(Role::Text, format!("{} by {}", song.name, song.by))
        .size(size.0, size.1)
        .draw(look);
}

/// Puts controls side by side, at a place of their own.
pub fn side_by_side(ui: &mut Ui, (x, y): (f32, f32), gap: f32, content: impl FnOnce(&mut Ui)) {
    ui.at(x, y, |ui| {
        ui.row(content).gap(gap);
    });
}

/// A drawing behind the controls, which nobody has to know about.
pub fn backdrop(ui: &mut Ui, draw: impl Fn(&mut Painter, kroma::Area) + 'static) {
    ui.at(0.0, 0.0, |ui| {
        ui.custom(Role::Group, "")
            .size(drawing::WIDTH, drawing::HEIGHT)
            .draw(move |paint: &mut Painter, state: &kroma::State| draw(paint, state.area));
    });
}
