# How Kroma is built and tested

## The parts

Kroma is five Rust packages. Apps only use the first one.

| Package | What it does |
| --- | --- |
| `kroma` | What apps use |
| `kroma-core` | Layout, input, focus, themes and motion. It uses no outside packages |
| `kroma-text` | Fonts and lines of text |
| `kroma-render` | Drawing with the graphics card (GPU) |
| `kroma-shell` | The window and screen readers |

Kroma calls your app's function when something it depends on changes, and sleeps the rest of the
time.

Most parts are written for Kroma. Outside packages are used for GPU access, text shaping, windows,
screen readers and PNG files. Kroma reads JPEG files itself. Each one is named in only one Kroma
package, so it can be replaced.

On Linux you need a Vulkan or OpenGL driver. Every desktop has one.

## How far each system is

| System | What has been tested |
| --- | --- |
| Windows | Every change is tested. Every example is opened in a real window, and one of them loses its graphics driver again and again |
| Linux | Every change is tested, and the pictures it draws are checked |
| Android | A test app opens, draws and takes typed text in an emulator, not on a real phone yet |
| macOS | On a Mac with an Apple chip, a test app opens, draws, and takes clicks and typing. Intel Macs aren't proven yet: Kroma builds for them, but nothing has been seen to draw there |
| iPhone | A test app builds and starts in Apple's simulator, but can't draw there. It hasn't been on a real phone |
| Web | Not started |

## Run the tests

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cd judges && cargo test --release    # compares Kroma's layout with taffy's
tools/crate-count.sh                 # counts outside packages for each system
```

- [`bench`](../bench) has the same counter app in egui, iced, Slint, GPUI and Kroma, with what each
  one measured.
- [`lab`](../lab) has the checks that need a person's eyes and fingers.

If a window stays empty, start the app with `KROMA_LOG=1`. It then writes to the terminal which
graphics card it uses, and what became of each frame.

## Licenses

Kroma is under the [MIT license](../LICENSE). [Licenses](licenses.md) says what belongs with an app
that uses it, and where the fonts and photos of the examples come from.
