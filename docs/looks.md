# Make it look your way

You decide how a control is drawn. Clicks, touch, the keyboard and screen readers keep working,
because they belong to the control and not to the drawing.

There are four ways to change a look. Start with the first, and go further only when you need to.

<p align="center">
  <img src="../assets/looks.png" alt="One Play button in four looks, and a volume knob" width="480" />
</p>

| You want | You write |
| --- | --- |
| Other colors, corners or fonts everywhere | `Theme::dark().accent(rgb(0xff6b35)).radius(10.0)` |
| One control to look different | `ui.button("Play").style(glass())` |
| To draw a control yourself | <code>ui.button("Play").look(&#124;paint, button&#124; { ... })</code> |
| A control that Kroma doesn't have | `ui.custom(Role::Slider, "Volume")` |

The [`looks` example](../crates/kroma/examples/looks.rs) shows all four.

## Fonts

You can use any font: one from the computer, or a TTF or OTF file of your own.

| You want | You write |
| --- | --- |
| One font for the whole app | `Theme::dark().font("Georgia")` |
| A font for one control | `ui.text("Hello").style(Style::new().font("Georgia"))` |
| Italic or bold text | `Style::new().italic(true).font_weight(700.0)` |
| To bring your own font file | `kroma::app("My app").add_font(include_bytes!("MyFont.ttf"))` |
| To add a font while the app runs | `ui.add_font(file)?` |
| The names of all fonts, as for a font picker | `ui.font_names()` |
| Another font inside your own drawing | <code>paint.font("Georgia", &#124;paint&#124; { ... })</code> |

- After you add a file, use the font by its name. `ui.add_font` tells you the name.
- When a font isn't on the computer, Kroma uses Inter, the font it comes with.
- When a font doesn't have a letter, Kroma takes that letter from another font.
- `MONOSPACE_FONT`, `SERIF_FONT` and `SYSTEM_FONT` stand for the computer's own fonts of that kind.
- WOFF fonts are made for web pages. Use the TTF or OTF file of the same font.
- If a file is broken, `ui.add_font` gives you an error, and an app that needs it from the start
  doesn't open.

The [`fonts` example](../crates/kroma/examples/fonts.rs) is a small font picker.

## What you can draw

A control doesn't have to be a box. In this picture everything can be clicked, even the turned
button:

<p align="center">
  <img src="../assets/console.png" alt="A wheel of ring-shaped buttons around a dial, a honeycomb of switches, a turned ticket with a button, and a smooth chart" width="720" />
</p>

Its code is in the [`console` example](../crates/kroma/examples/console).

- **Shapes:** boxes, circles, lines, and free shapes with curves and holes. `Path::svg` reads shapes
  that you export from Figma and other design tools.
- **Lines:** any width, with round or flat ends, dashes and dots.
- **Colors:** one color, or many that flow into each other, on shapes, lines and text.
- **Shadows and glows:** under boxes.
- **Pictures:** in a box, or cut to any shape.
- **Place:** turn, resize, fade or cut off anything. `ui.at` puts it anywhere.
- **Clicks:** with `form`, only the shape itself can be clicked, so a slice of a ring is a real
  button.

## What you can't draw yet

- Blurred glass
- Your own GPU programs (shaders)
- Shadows under free shapes
- Blend modes
- Text with extra space between its letters, or bent along a curve
