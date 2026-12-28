//! Tabs, which no font has a letter for. They are laid out as spaces that reach to the next stop.

use std::borrow::Cow;
use std::ops::Range;

use parley::layout::Layout;

use crate::Mark;

/// A tab ends below every fourth letter, counted in spaces, as in most editors for code.
const SPACES: f32 = 4.0;
/// A tab is never narrower than a space, or it wouldn't show. This much less is only rounding.
const NARROWEST: f32 = 0.98;

/// How much wider than a space each tab is, in logical pixels.
pub(crate) type Tabs = Vec<(Range<usize>, f32)>;

/// The text with a space for every tab. Both have one byte, so every letter stays where it is.
pub(crate) fn as_spaces(text: &str) -> Cow<'_, str> {
    if text.contains('\t') {
        text.replace('\t', " ").into()
    } else {
        text.into()
    }
}

/// Finds out how far the tabs of a text reach. The layout has spaces for them and wraps nowhere.
pub(crate) fn measure(text: &str, layout: &Layout<Mark>, scale: f32) -> Tabs {
    let mut tabs = Tabs::new();
    for line in layout.lines() {
        let clusters = line.runs().flat_map(|run| {
            let clusters = run.clusters();
            clusters.map(|cluster| (cluster.text_range(), cluster.advance() / scale))
        });
        // Text that is read from the right is listed as it shows, and tabs follow the reading.
        let mut clusters: Vec<_> = clusters.collect();
        clusters.sort_by_key(|(bytes, _)| bytes.start);
        let mut x = 0.0;
        for (bytes, width) in clusters {
            if !text[bytes.clone()].starts_with('\t') {
                x += width;
                continue;
            }
            let stop = width * SPACES;
            if stop <= 0.0 {
                continue;
            }
            let next = ((x + width * NARROWEST) / stop).ceil() * stop;
            tabs.push((bytes, next - x - width));
            x = next;
        }
    }
    tabs
}
