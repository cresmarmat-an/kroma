//! Skerry, a level editor for games with land in them. It draws the level as a printed walking
//! map: thin brown lines join places of the same height, and everything a designer adds is in one
//! magenta ink on top. Everything works: shape the land, move people, drag a path, press Play.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod bar;
mod contour;
mod details;
mod dial;
mod glyph;
mod ink;
mod land;
mod level;
mod map;
mod marks;
mod names;
mod objects;
mod parts;
mod profile;
mod route;
mod sheet;
mod tools;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut skerry = app::Skerry::open()?;
    let mut window = kroma::app("north_shore.map - Skerry")
        .theme(ink::theme())
        .size(app::SIZE.width, app::SIZE.height);
    for font in ink::FONTS {
        window = window.add_font(font);
    }
    window.run(move |ui| skerry.show(ui))?;
    Ok(())
}
