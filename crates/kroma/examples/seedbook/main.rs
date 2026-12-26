//! A small app like the ones people really need: the book of a seed library. It opens, edits and
//! saves a file, and uses nothing but the controls that come with Kroma.
//!
//! Run it with `cargo run --example seedbook`, or give it a file of your own:
//! `cargo run --example seedbook -- my-seeds.txt`

mod book;
mod desk;
mod packet;

use std::path::PathBuf;

fn main() -> kroma::Result {
    let file = std::env::args_os().nth(1).map(PathBuf::from);
    let mut desk = desk::Desk::open(file);
    kroma::app("Seedbook")
        .theme(desk::theme(false))
        .size(1080.0, 700.0)
        .min_size(720.0, 460.0)
        .run(move |ui| desk.show(ui))
}
