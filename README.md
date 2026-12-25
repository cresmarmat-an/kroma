<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/title-dark.png" />
    <img src="assets/title-light.png" alt="Kroma" width="440" />
  </picture>
</h1>

<p align="center">
  <a href="https://github.com/cresmarmat-an/kroma/actions/workflows/ci.yml"><img src="https://github.com/cresmarmat-an/kroma/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI status" /></a>
</p>

<p align="center">An easy UI framework in Rust, for apps and tools of every kind.</p>

<p align="center">
  <img src="assets/leadline.jpg" alt="Leadline, a dive planner: jellyfish behind moving water, a map of dive places, two sea photos, and a round yellow Dive button that the panels curve around" width="100%" />
</p>

<p align="center">
  <img src="assets/leadline-drag.webp" alt="The Dive button is dragged over the water and between the panels. The panels make way for it, and the water ripples" width="49%" />
  <img src="assets/leadline-dive.webp" alt="The sea rises over a rocky island as the dive begins, and the light fades" width="49%" />
</p>

<p align="center">
  <sub>
    Photos by RaDu GaLaN (<a href="https://creativecommons.org/licenses/by-sa/3.0/">CC BY-SA 3.0</a>),
    Jim Coleman (<a href="https://creativecommons.org/licenses/by-sa/2.0/">CC BY-SA 2.0</a>) and
    sigisagi (<a href="https://creativecommons.org/licenses/by-sa/4.0/">CC BY-SA 4.0</a>), cut and moved by Kroma.
    Each photo keeps its own license.
    <a href="crates/kroma/examples/leadline/photos/CREDITS.md">More about the photos</a>
  </sub>
</p>

This dive planner is made with Kroma. You can run it yourself, and everything in it works.

- **Easy:** a small app is about ten lines of code.
- **Your own look:** change the colors, use any font, draw every button yourself, or bring your own
  shaders.
- **Light:** when nothing changes on the screen, your app rests.

## Your first app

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

This opens a window with a number and a button. Each click adds one.

To use Kroma in your own project:

```sh
cargo add kroma --git https://github.com/cresmarmat-an/kroma
```

## Try the examples

You need [Rust](https://rust-lang.org/tools/install) 1.96 or newer. Download this project, open a
terminal in its folder, and run:

```sh
cargo run --release --example leadline
```

Change `leadline` to `playhouse`, `ember`, `counter`, `settings`, `list`, `fonts`, `looks` or
`console` to see the others.

## What works today

Kroma is new. It can still change, so don't build a finished product on it yet.

| System | Today |
| --- | --- |
| Windows | Works |
| Linux | Works |
| Android | Early test |
| macOS | Early test, works on Apple chips |
| iPhone | Early test, not working yet |

**Ready:** text, text fields, buttons, switches, sliders, pictures, scrolling, long lists, themes
and animation.

**Not ready:** menus, tables, large text boxes, 3D views and blur.

## Learn more

- [Make it look your way](docs/looks.md)
- [How Kroma is built and tested](docs/inside.md)
- [Speed next to other frameworks](bench)

Kroma is free to use under the [MIT license](LICENSE).
