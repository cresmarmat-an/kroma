<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/title-dark.png" />
    <img src="assets/title-light.png" alt="Kroma" width="440" />
  </picture>
</h1>

<p align="center">
  <a href="https://github.com/cresmarmat-an/kroma/actions/workflows/ci.yml"><img src="https://github.com/cresmarmat-an/kroma/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI status" /></a>
</p>

<p align="center">An easy, GPU-drawn UI framework in Rust for apps and tools of every kind, on computers and phones.</p>

<p align="center">
  <img src="assets/ember.png" alt="Ember, an editor for game effects: presets on the left, connected nodes with a burning campfire in the middle, a color wheel and sliders on the right, and a timeline below" width="100%" />
</p>

<p align="center">
  <img src="assets/ember-nodes.png" alt="Close-up of three nodes: waves of noise, turbulence values, and a violet gradient with four handles" width="32%" />
  <img src="assets/ember-output.png" alt="Close-up of the output node with a teal flame" width="32%" />
  <img src="assets/ember-wheel.png" alt="Close-up of four color swatches above a color wheel" width="32%" />
</p>

This is [Ember](crates/kroma/examples/ember), an example app that edits game effects. Kroma draws
every pixel, the flame and the name at the top included. The nodes, the wheel, the timeline and the
search all work: `cargo run --release --example ember`.

## Where it runs

The same code is meant for every system here. This is how far each one is:

| System | So far |
| --- | --- |
| Windows | Works, and is tested on every push |
| Linux | Works, and is tested on every push |
| Android | A check app opens, draws and takes typed text in an emulator. No real phone has tried it yet |
| macOS | Builds. It hasn't been run yet |
| iPhone | Builds and starts in the simulator, but doesn't draw there yet |
| Web | Not started |

## A first app

A whole Kroma app is one function and your own plain variables:

```rust
fn main() -> kroma::Result {
    let mut count = 0;
    kroma::run("Counter", move |ui| {
        ui.heading(format!("Count: {count}"));
        if ui.button("Add one").clicked() {
            count += 1;
        }
    })
}
```

Kroma calls that function when something it depends on changes, and sleeps the rest of the time.

## Looks

You draw a control the way you want it, and clicking, focus, touch and screen readers keep
working, because they belong to the control and not to its drawing. Nothing has to be a box:

<p align="center">
  <img src="assets/console.png" alt="A wheel of ring-shaped buttons around a dial, a honeycomb of switches, a tilted ticket with a button, and a smooth chart" width="720" />
</p>

Everything in this picture works, down to the tilted button.
[`console`](crates/kroma/examples/console) has its code. A look can use:

- **Shapes:** boxes, circles, lines at any angle, and paths with straight lines, curves, arcs and
  holes. `Path::svg` reads the path text that Figma and other tools export.
- **Lines:** any width, round or flat ends, round or sharp corners, dashes and dots.
- **Colors:** gradients with as many colors as you like, in a line, outwards or around, on shapes,
  lines and text. Shadows and glows go under boxes.
- **Placement:** turn, resize, fade and cut off anything, and put it anywhere with `ui.at`.
- **Pictures:** in a box or cut to any shape.
- **Reactions:** `form` makes only the shape itself react, so a slice of a ring is a real button.

There are four levels, and you only go as deep as you need:

<p align="center">
  <img src="assets/looks.png" alt="One Play button in four looks, and a volume knob" width="480" />
</p>

| You want | You write |
| --- | --- |
| Other colors, corners or fonts everywhere | `Theme::dark().accent(rgb(0xff6b35)).radius(10.0)` |
| One control to differ | `ui.button("Play").style(glass())` |
| Your own drawing of a control | <code>ui.button("Play").look(&#124;paint, button&#124; { ... })</code> |
| A control that doesn't exist yet | `ui.custom(Role::Slider, "Volume")` |

[`looks.rs`](crates/kroma/examples/looks.rs) has all four.

## Status

Kroma is young: nothing is on crates.io, and the API will still change.

- **Works:** text, text fields, buttons, toggles, sliders, pictures, rows, columns, cards,
  scrolling, lists of any length, themes, motion, mouse, touch, keyboard focus and screen reader
  names.
- **Missing controls:** text fields with several lines, menus, tables, docking and 3D views.
- **Missing effects:** glass blur, your own shaders, shadows under paths, blend modes, and text
  that is italic, spaced out or bent along a path.

## Trying it

You need Rust 1.96 or later. On Linux you also need a Vulkan or OpenGL driver, which every
desktop has.

```sh
cargo run --release --example ember
cargo run --release --example counter
cargo run --release --example looks
cargo run --release --example console
cargo run --release --example list
cargo run --release --example settings
```

## Inside

| Crate | Job |
| --- | --- |
| `kroma` | What apps use |
| `kroma-core` | Layout, input, focus, themes and motion, with no outside crates |
| `kroma-text` | Fonts and lines of text |
| `kroma-render` | Drawing on the GPU |
| `kroma-shell` | The window and screen readers |

Kroma writes most parts itself. Outside crates are kept for GPU access, text shaping, windows,
screen readers and PNG files, and each is named in only one Kroma crate, so it can be replaced.

## Checks

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cd judges && cargo test --release    # Kroma's layout against taffy's
tools/crate-count.sh                 # outside crates per system
```

[`bench`](bench) has the same counter in egui, iced, Slint and GPUI, with what each one measured.
[`lab`](lab) has the checks that need a person's eyes and fingers.

The font inside Kroma is Inter, under the [SIL Open Font License](crates/kroma-text/fonts/OFL.txt).
Kroma itself is under the [MIT license](LICENSE).
