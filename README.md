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
  <img src="assets/ember.png" alt="Ember, an editor for game effects: presets on the left, connected boxes with a burning campfire in the middle, a color wheel and sliders on the right, and a timeline below" width="100%" />
</p>

<p align="center">
  <img src="assets/ember-nodes.png" alt="Close-up of three connected boxes: waves of noise, turbulence values, and a violet color strip" width="32%" />
  <img src="assets/ember-output.png" alt="Close-up of a teal flame" width="32%" />
  <img src="assets/ember-wheel.png" alt="Close-up of four colors above a color wheel" width="32%" />
</p>

This app is made with Kroma. You can run it yourself, and everything in it works.

- **Easy:** a small app is about ten lines of code.
- **Your own look:** change the colors, use any font, or draw every button yourself.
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
cargo run --release --example ember
```

Change `ember` to `counter`, `settings`, `list`, `fonts`, `looks` or `console` to see the others.

## What works today

Kroma is new. It can still change, so don't build a finished product on it yet.

| System | Today |
| --- | --- |
| Windows | Works |
| Linux | Works |
| Android | Early test |
| macOS | Not tried yet |
| iPhone | Early test, not working yet |

**Ready:** text, text fields, buttons, switches, sliders, pictures, scrolling, long lists, themes
and animation.

**Not ready:** menus, tables, large text boxes, 3D views and blur.

## Learn more

- [Make it look your way](docs/looks.md)
- [How Kroma is built and tested](docs/inside.md)
- [Speed next to other frameworks](bench)

Kroma is free to use under the [MIT license](LICENSE).
