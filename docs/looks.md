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
- Text that is slanted, spaced out or bent along a curve
