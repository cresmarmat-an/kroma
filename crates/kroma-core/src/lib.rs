//! The part of Kroma that needs no window and no GPU.
//!
//! It takes in events, runs the code that describes a window, and hands out a list of things to
//! draw. Everything in it can be tested without opening a window.

pub mod builder;
pub mod color;
pub mod cursor;
pub mod edit;
pub mod element;
pub mod engine;
pub mod fill;
pub mod geometry;
mod hash;
pub mod id;
pub mod image;
pub mod input;
pub mod keys;
pub mod layout;
pub mod look;
pub mod measured;
pub mod motion;
pub mod paint;
pub mod path;
pub mod popup;
pub mod rich;
pub mod scroll;
pub mod semantics;
pub mod shader;
pub mod style;
pub mod text;
pub mod theme;
pub mod transform;
pub mod typing;
pub mod wake;
pub mod window;
