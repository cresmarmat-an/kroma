//! Everything in Kroma, except that running a program takes its pictures instead of opening its
//! window. So every picture on the website is drawn by the very code beside it.

mod shots;

use std::fmt::Write;
use std::path::{Path as FilePath, PathBuf};

use kroma_core::input::{Event, Pointer};
use real_kroma::testing::Tester;

pub use real_kroma::*;

use shots::{Act, Shot};

/// Names the folder that the pictures go to.
const FOLDER: &str = "KROMA_PICTURES";
/// Physical pixels in a logical one: for ordinary screens and for sharp ones.
const SCALES: [f32; 2] = [1.0, 2.0];
/// Keeps the programs here apart from the same ones that do open a window.
const PREFIX: &str = "studio-";
const OUTSIDE: Point = Point::new(-100.0, -100.0);

/// Stands in for [`real_kroma::run`].
pub fn run(title: impl Into<String>, view: impl FnMut(&mut Ui) + 'static) -> Result {
    app(title).run(view)
}

/// Stands in for [`real_kroma::app`].
pub fn app(_title: impl Into<String>) -> App {
    App {
        theme: None,
        size: Size::new(720.0, 480.0),
    }
}

/// Stands in for [`real_kroma::App`].
pub struct App {
    theme: Option<Theme>,
    size: Size,
}

impl App {
    /// Sets the theme. Without one, every picture is taken in light and in dark.
    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = Some(theme);
        self
    }

    /// Sets the size of the window's inside in logical pixels.
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.size = Size::new(width, height);
        self
    }

    /// Takes the pictures that the program's name asks for.
    pub fn run(self, view: impl FnMut(&mut Ui) + 'static) -> Result {
        let folder = PathBuf::from(std::env::var_os(FOLDER).ok_or("KROMA_PICTURES is not set")?);
        let program = std::env::current_exe()?;
        let program = program
            .file_stem()
            .and_then(|name| name.to_str()?.strip_prefix(PREFIX))
            .ok_or("the name of a program here starts with studio-")?
            .to_owned();
        let mut tester = Tester::new(view);
        for shot in shots::of(&program) {
            let size = shot.size.unwrap_or(self.size);
            tester = tester.window(size.width, size.height, 1.0);
            for act in &shot.acts {
                act.play(&mut tester)?;
            }
            for (ending, theme) in self.themes() {
                tester = tester.theme(theme);
                let name = format!("{}{ending}", shot.name);
                tester = take(tester, &shot, size, &folder.join(name))?;
            }
        }
        Ok(())
    }

    fn themes(&self) -> Vec<(&'static str, Theme)> {
        match &self.theme {
            Some(theme) => vec![("", theme.clone())],
            None => vec![("-light", Theme::light()), ("-dark", Theme::dark())],
        }
    }
}

/// Draws one picture in every scale, and writes down where its buttons are.
fn take(mut tester: Tester, shot: &Shot, size: Size, file: &FilePath) -> Result<Tester> {
    for scale in SCALES {
        tester = tester.window(size.width, size.height, scale);
        let name = format!("{}@{scale}x.png", file.display());
        tester.screenshot()?.save(name)?;
    }
    tester = tester.window(size.width, size.height, 1.0);
    if shot.finds_buttons {
        std::fs::write(file.with_extension("places"), places(&tester, size)?)?;
    }
    Ok(tester)
}

/// The left, top, width and height of every button, in percent of the picture.
fn places(tester: &Tester, size: Size) -> Result<String> {
    let mut places = String::new();
    for element in tester.elements() {
        if element.role == Role::Button {
            let area = element.area;
            let across = |length: f32| length / size.width * 100.0;
            let down = |length: f32| length / size.height * 100.0;
            writeln!(
                places,
                "{:.3} {:.3} {:.3} {:.3} {}",
                across(area.x),
                down(area.y),
                across(area.width),
                down(area.height),
                element.label
            )?;
        }
    }
    Ok(places)
}

impl Act {
    fn play(&self, tester: &mut Tester) -> Result {
        match self {
            Self::Click(label) => tester.click(label)?,
            Self::Hover(label) => tester.hover(label)?,
            Self::Drag(label, x, y) => tester.drag(label, *x, *y)?,
            Self::Scroll(label, x, y) => tester.scroll(label, *x, *y)?,
            Self::ClickAt(x, y) => tester.send(&[
                Event::Moved(Pointer::Mouse, Point::new(*x, *y)),
                Event::Down(Pointer::Mouse),
                Event::Up(Pointer::Mouse),
            ]),
            Self::Press(label) => tester.press(label)?,
            Self::Release => tester.release(),
            Self::Leave => tester.send(&[Event::Moved(Pointer::Mouse, OUTSIDE)]),
        }
        Ok(())
    }
}
