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
- **Complete:** menus, dialogs, tables, trees, tabs and text fields come with it, for the mouse,
  touch, the keyboard and screen readers.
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

To use Kroma in your own project, you need [Rust](https://rust-lang.org/tools/install) 1.96 or newer:

```sh
cargo add kroma --git https://github.com/cresmarmat-an/kroma --tag v0.1.1
```

[The website](https://cresmarmat-an.github.io/kroma/) has tutorials that start from here.

## Try the examples

<p align="center">
  <img src="assets/hopper.jpg" alt="Hopper, an editor for pixel animations: a jumping frog on a green cutting mat, with tools, colors and a strip of film" width="49%" />
  <img src="assets/weather.jpg" alt="Hollin Fell, a weather log: typed lines on striped printer paper, beside a drum with a pen that draws the air pressure" width="49%" />
</p>
<p align="center">
  <img src="assets/playhouse.png" alt="Playhouse, a ticket office: curved rows of small chairs on pink paper face a stage with a ship" width="49%" />
  <img src="assets/seedbook.jpg" alt="Seedbook, a small app with menus, a tree, a table and a form" width="49%" />
</p>

Download this project, open a terminal in its folder, and run:

```sh
cargo run --release --example leadline
```

| Name | What it is |
| --- | --- |
| `leadline` | The dive planner at the top |
| `hopper` | An editor for pixel animations |
| `weather` | The log of a weather station, with a hundred thousand lines |
| `playhouse` | A ticket office where every chair is a button |
| `looks` | One music player that is drawn in three ways |
| `fonts` | A sheet that shows every font on your computer |
| `seedbook` | A small app with a file, menus and a table, made only from ready controls |
| `ruler` | A reading ruler that lies over all other programs, made of three windows |
| `settings` | A plain form |
| `counter` | The app from above |

## What works today

Kroma 0.1 is stable on Windows and Linux. The other systems are previews: try them, but don't build on
them yet.

| System | Today |
| --- | --- |
| Windows | Stable |
| Linux | Stable |
| macOS | Preview, works on Apple chips |
| Android | Preview, works in an emulator |
| iPhone | Preview, not proven yet |

**Ready:** text, buttons, switches, tick boxes, sliders, text fields and large text boxes, drop-down
lists, menus, dialogs, tabs, tables, trees, split panels, pictures, scrolling, long lists, themes,
animation, shortcuts, dropped files and your own shaders.

**New in 0.1.1:** popovers, drag and drop, frosted glass, blend modes, text with links and several
styles, text that can be selected, pasted pictures, colored code, and title bars of your own. The
[changelog](CHANGELOG.md) has the details.

**Coming in the next version:** more than one window, see-through windows, windows of any
form, and text areas for code with line numbers and Tab.

**Not ready:** file dialogs, 3D views and the web. [Known issues](docs/known-issues.md)
has the whole list, and what to do instead.

**What you can count on:** versions that start with 0.1 only add and fix things, so your app
keeps building when you update. Version 0.2 may rename some, and the [changelog](CHANGELOG.md) will say how to
follow.

## Learn more

- [Build a real app](docs/apps.md): files, shortcuts, slow work, tests, and giving it to others
- [Make it look your way](docs/looks.md)
- [Tutorials and the full reference](https://cresmarmat-an.github.io/kroma/)
- [Known issues](docs/known-issues.md)
- [How Kroma is built and tested](docs/inside.md)
- [Speed next to other frameworks](bench)

Kroma is free to use under the [MIT license](LICENSE). [What that means for your app](docs/licenses.md).
