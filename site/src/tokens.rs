//! The site wears Kroma's own default themes, so a window without a frame has no seam on a page.

use kroma::{Color, Theme};

/// The colors and distances of both themes as CSS variables.
pub fn css() -> String {
    format!(
        ":root {{\n  color-scheme: light dark;\n{}}}\n\
         @media (prefers-color-scheme: dark) {{\n:root {{\n{}}}\n}}\n",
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
