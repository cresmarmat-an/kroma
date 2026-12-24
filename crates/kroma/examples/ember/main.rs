//! Ember, an editor for game effects: presets, a node graph with a live preview, a color wheel
//! and a timeline. Everything on screen works, and all of it is drawn by Kroma.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod bar;
mod colors;
mod effect;
mod graph;
mod inspector;
mod library;
mod parts;
mod timeline;

fn main() -> kroma::Result {
    let mut ember = app::Ember::default();
    kroma::app("Ember")
        .theme(colors::theme())
        .size(app::SIZE.width, app::SIZE.height)
        .run(move |ui| ember.show(ui))
}
