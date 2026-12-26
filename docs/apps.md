# Build a real app

What most apps need besides buttons. The [`seedbook` example](../crates/kroma/examples/seedbook) uses
nearly all of it in one small app.

## Keep your data

The function that you give to Kroma describes the window. Kroma calls it again whenever something
changes. So your data stays in plain variables or in a struct, and there is nothing to update by
hand:

```rust
struct Notes {
    text: String,
    is_changed: bool,
}

fn main() -> kroma::Result {
    let mut notes = Notes { text: String::new(), is_changed: false };
    kroma::run("Notes", move |ui| {
        if ui.text_area("Notes", &mut notes.text).changed() {
            notes.is_changed = true;
        }
    })
}
```

Don't do slow work in that function, or the window waits for it. Give it to
[another thread](#do-slow-work).

## Menus and shortcuts

`keys` shows the keys in a menu, and `shortcut` makes them work:

```rust
let mut wants_to_save = ui.shortcut("Ctrl+S");
ui.menu_bar(|ui| {
    ui.menu("File", |ui| {
        wants_to_save |= ui.item("Save").keys("Ctrl+S").clicked();
    });
});
```

On a Mac, Ctrl means Command.

## Open and save files

Kroma has no file dialogs of its own. The `rfd` package opens the ones of the system:

```sh
cargo add rfd
```

```rust
if ui.button("Open").clicked()
    && let Some(file) = rfd::FileDialog::new().pick_file()
{
    match std::fs::read_to_string(&file) {
        Ok(text) => notes.text = text,
        Err(error) => trouble = error.to_string(),
    }
}
```

People can also drop files on the window. `ui.dropped_files()` lists the ones that just landed.

## Ask before closing

An app that calls `close_asked` decides itself when the window closes:

```rust
if ui.close_asked() {
    if notes.is_changed {
        is_asking = true;
    } else {
        ui.close_window();
    }
}
ui.dialog("Close without saving?", &mut is_asking, |ui| {
    if ui.main_button("Close").clicked() {
        ui.close_window();
    }
});
```

Escape closes the dialog.

## Do slow work

Start a thread, and let it wake the window when it is done:

```rust
let (send, receive) = std::sync::mpsc::channel();

// In the window's function:
if let Ok(found) = receive.try_recv() {
    results = found;
}
if ui.button("Search").clicked() {
    let (send, waker) = (send.clone(), ui.waker());
    std::thread::spawn(move || {
        if send.send(search_everything()).is_ok() {
            waker.wake();
        }
    });
}
```

`ui.busy("Searching")` shows that something is going on.

## Light and dark

An app without a theme of its own follows the system. To let people choose, change the theme while
the app runs:

```rust
if ui.toggle("Dark", &mut is_dark).changed() {
    ui.set_theme(if is_dark { Theme::dark() } else { Theme::light() });
}
```

## The window

| You want | You write |
| --- | --- |
| Its first size | `kroma::app("Notes").size(900.0, 600.0)` |
| A size it can't go below | `.min_size(400.0, 300.0)` |
| An icon | `.icon(kroma::png(include_bytes!("icon.png"))?)` |
| Other words in the title bar | `ui.set_title("Notes - letter.txt")` |
| The whole screen | `ui.set_full_screen(true)` |
| No space at the edges | `ui.margin(0.0)` |
| To open a web page | `ui.link("Help", "https://example.com")` |

## Test it

`Tester` runs your app without a window. It finds things by the words on them, so a test reads like
what a person does:

```rust
use kroma::testing::{TestError, Tester};

#[test]
fn it_counts() -> Result<(), TestError> {
    let mut count = 0;
    let mut app = Tester::new(move |ui| {
        ui.text(format!("Count: {count}"));
        if ui.button("Add one").clicked() {
            count += 1;
        }
    });
    app.click("Add one")?;
    assert!(app.has("Count: 1"));
    app.screenshot()?.save("counter.png")?; // needs a graphics driver
    Ok(())
}
```

It also drags, types, scrolls and presses keys. `is_moving` finds animations that never end.

## Give it to others

- **Build it with** `cargo build --release`. The program is in `target/release`, and it needs no
  other files from Kroma.
- **On Windows,** put this line at the top of `main.rs`, or a black window opens beside yours:

  ```rust
  #![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
  ```

- **For Windows computers without Visual C++,** build with
  `RUSTFLAGS="-C target-feature=+crt-static"`.
- **Smaller programs:** add this to your `Cargo.toml`. Building takes longer.

  ```toml
  [profile.release]
  lto = true
  codegen-units = 1
  strip = true
  ```

- **License notes:** see [Licenses](licenses.md) for the few lines that belong with your app.

## When something goes wrong

- A window that can't open gives you an error with advice, such as to update the graphics driver.
- When the graphics driver stops or is updated, the app goes on by itself.
- A mistake in a shader turns its shape pink, and the terminal says which line it is in.
- Start the app with `KROMA_LOG=1`, and it says which graphics card it uses and what became of each
  frame.
- [Known issues](known-issues.md) lists what doesn't work yet.
