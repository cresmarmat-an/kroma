/*!
    Kroma's own `Path::cut`, for the panels of the website. The page says where a panel and the
    things on it are, and gets the outline that is left.

    A browser can only pass numbers to a function like these. So the panel stays here between
    calls, and the page reads its outline from this module's memory.
*/

use std::cell::RefCell;

use kroma_core::geometry::Area;
use kroma_core::path::{Path, Step};

/// What each step of the outline starts with. `static/live.js` knows these numbers too.
const MOVE: f32 = 0.0;
const LINE: f32 = 1.0;
const BEND: f32 = 2.0;
const CURVE: f32 = 3.0;
const CLOSE: f32 = 4.0;

thread_local! {
    static PANEL: RefCell<Path> = RefCell::default();
    static OUTLINE: RefCell<Vec<f32>> = const { RefCell::new(Vec::new()) };
}

/// Starts with a panel that has nothing on it, measured from its own top left corner.
#[unsafe(no_mangle)]
pub extern "C" fn start(width: f32, height: f32, radius: f32) {
    let area = Area::new(0.0, 0.0, width, height);
    PANEL.set(Path::rounded(area, [radius; 4]));
}

/// Makes room for something with round corners, with the same gap all the way around it.
#[unsafe(no_mangle)]
pub extern "C" fn make_way(
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    radius: f32,
    gap: f32,
    lip: f32,
) {
    let thing = Path::rounded(Area::new(x, y, width, height), [radius; 4]);
    PANEL.with_borrow_mut(|panel| *panel = panel.cut(&thing, gap, lip));
}

/// Writes the outline down, and says how many numbers it has.
#[unsafe(no_mangle)]
pub extern "C" fn finish() -> usize {
    PANEL.with_borrow(|panel| {
        OUTLINE.with_borrow_mut(|numbers| {
            numbers.clear();
            for step in panel.steps() {
                match *step {
                    Step::Move(to) => numbers.extend([MOVE, to.x, to.y]),
                    Step::Line(to) => numbers.extend([LINE, to.x, to.y]),
                    Step::Bend(by, to) => numbers.extend([BEND, by.x, by.y, to.x, to.y]),
                    Step::Curve(from, by, to) => {
                        numbers.extend([CURVE, from.x, from.y, by.x, by.y, to.x, to.y]);
                    }
                    Step::Close => numbers.push(CLOSE),
                }
            }
            numbers.len()
        })
    })
}

/// Where the outline begins in this module's memory.
#[unsafe(no_mangle)]
pub extern "C" fn outline() -> *const f32 {
    OUTLINE.with_borrow(|numbers| numbers.as_ptr())
}
