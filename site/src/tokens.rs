//! The site wears Kroma's own default themes, so a window without a frame has no seam on a page.

use kroma::{Color, Theme};

/**
    The colors and distances of both themes as CSS variables. The script needs both backgrounds
    at once, to keep a picked color visible when the computer switches between light and dark.
*/
pub fn css() -> String {
    format!(
        ":root {{\n  color-scheme: light dark;\n  --light-background: {};\n  --dark-background: {};\n{}}}\n\
         @media (prefers-color-scheme: dark) {{\n:root {{\n{}}}\n}}\n",
        hex(Theme::light().background),
        hex(Theme::dark().background),
        variables(&Theme::light()),
        variables(&Theme::dark()),
    )
}

fn variables(theme: &Theme) -> String {
    let colors = [
        ("background", theme.background),
        ("surface", theme.surface),
        ("control", theme.control),
        ("outline", theme.outline),
        ("text", theme.text),
        ("quiet", theme.text_quiet),
        ("theme-accent", theme.accent),
        ("on-theme-accent", theme.accent.readable_text()),
        // Black if that one is white, and the other way around.
        (
            "off-theme-accent",
            theme.accent.readable_text().readable_text(),
        ),
    ];
    let mut css: String = colors
        .iter()
        .map(|(name, color)| format!("  --{name}: {};\n", hex(*color)))
        .collect();
    css += &format!("  --radius: {}px;\n", theme.radius);
    css
}

fn hex(color: Color) -> String {
    let byte = |part: f32| (part * 255.0).round() as u8;
    format!(
        "#{:02x}{:02x}{:02x}",
        byte(color.red),
        byte(color.green),
        byte(color.blue)
    )
}
