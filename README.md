<p align="center">
  <img src="assets/icon.svg" alt="Kroma icon" width="128" height="128" />
</p>

<h1 align="center">Kroma</h1>

<p align="center">
  <a href="https://github.com/cresmarmat-an/kroma/actions/workflows/ci.yml"><img src="https://github.com/cresmarmat-an/kroma/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI status" /></a>
</p>

<p align="center">An easy, GPU-drawn UI framework in Rust for desktop apps and tools.</p>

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

Any control can look like anything. Clicking, focus, touch and screen readers keep working,
because they belong to the control and not to its drawing.

<p align="center">
  <img src="assets/looks.png" alt="One Play button in four looks, and a volume knob" width="480" />
</p>

There are four levels, and you only go as deep as you need:

| You want | You write |
| --- | --- |
| Other colors, corners or fonts everywhere | `Theme::dark().accent(rgb(0xff6b35)).radius(10.0)` |
| One control to differ | `ui.button("Play").style(glass())` |
| Your own drawing of a control | <code>ui.button("Play").look(&#124;paint, button&#124; { ... })</code> |
| A control that doesn't exist yet | `ui.custom(Role::Slider, "Volume")` |

[`looks.rs`](crates/kroma/examples/looks.rs) has all four.

## Status

Kroma is at its first window: nothing is on crates.io, and the API will still change.

- **Works:** text, buttons, toggles, sliders, pictures, rows, columns, cards, themes, motion,
  mouse, touch, keyboard focus and screen reader names.
- **Missing:** text fields, scrolling, menus, tables, docking and 3D views.
- **Systems:** Windows and Linux are tested on every push. On Android a check app opens, draws and
  takes typed text in an emulator, but there is no finished support. macOS has never been tried.

## Trying it

You need Rust 1.96 or later. On Linux you also need a Vulkan or OpenGL driver, which every
desktop has.

```sh
cargo run --release --example counter
cargo run --release --example looks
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
