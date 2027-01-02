# Build a real app

What most apps need besides buttons. The [`seedbook` example](../crates/kroma/examples/seedbook) uses
nearly all of it in one small app.

Parts marked with **0.1.1** are new in that version. **Next version** means that they are on the main
branch, and in no version yet.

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

A shortcut counts once, however long its keys are held. **Next version:** for small steps, such as
zooming, `ui.repeating_shortcut("Ctrl+Plus")` counts again and again. Shortcuts with Ctrl and Alt
work too then, such as `"Ctrl+Alt+S"`. While somebody types, your app also gets Ctrl+Shift with C,
V or X if it asks for them, and the arrow keys up and down from a text with one line.

A few keyboards write extra letters with Ctrl and Alt. On a German one in Windows, Ctrl+Alt+Q writes
an @, and goes on doing that. Some Linux desktops keep Ctrl+Alt with the arrow keys for themselves.

**0.1.1:** `ui.modifiers()` says which keys are held, as for a click with Shift:

```rust
if ui.button(name).clicked() {
    if ui.modifiers().shift {
        picked.push(name);
    } else {
        picked = vec![name];
    }
}
```

## Make everything larger

**Next version:** `ui.set_zoom` makes everything in the window larger or smaller, on top of the
scaling of the screen. Call it once at the top of your code:

```rust
ui.set_zoom(settings.zoom); // 1.25 is a quarter larger.
```

The window itself keeps its size, so less fits in, and `ui.window_size()` gets smaller. To open the
window as large again later, multiply that size by `ui.zoom()` before you save it.

## Save when people look away

**Next version:** `ui.has_focus()` says whether your window has the keyboard. Your code runs again
when that changes:

```rust
if unsaved && !ui.has_focus() {
    unsaved = std::fs::write("notes.txt", &text).is_err();
}
```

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

**0.1.1:** `ui.pasted_image()` gives you a picture that somebody pastes with Ctrl+V, such as a
screenshot. `ui.pasted_text()` does the same for text while no field has the keyboard.

## Send a message with Enter

**0.1.1:**

```rust
let mut field = ui.text_area("Message", &mut message).submit_on_enter(true);
if field.submitted() {
    field.request_focus();
    sent.push(std::mem::take(&mut message));
}
```

Shift with Enter breaks the line. `request_focus` gives a control the keyboard.

## Small panels and toolbars

**0.1.1:** A popover belongs to the control above it. A click elsewhere and Escape close it:

```rust
let button = ui.button("Filter");
is_filtering |= button.clicked();
button.popover(&mut is_filtering, |ui| {
    ui.text_field("Contains", &mut words);
});
```

| You want | You write |
| --- | --- |
| A toolbar that never gets a second line | <code>ui.bar(&#124;ui&#124; { ... })</code> |
| A row that stays on one line | `.wrap(false)` after `ui.row` |
| Two panels that share the window | `ui.split_with(Split::share(Side::Left, 0.3), ...)` |
| Panels that touch | `Split::new(Side::Left, 240.0).thin()` |
| A wide dialog | `ui.dialog_sized("Export", &mut is_open, 720.0, ...)` |
| **Next version:** a dialog near the top, without a heading | `ui.dialog_with(Dialog::new("Commands").heading(false).top(48.0), &mut is_open, ...)` |

## Drag one thing onto another

**0.1.1:** Anything can be picked up with the mouse, and anything can take it. What travels is a
value of your own type, and only a place for that type lights up:

```rust
ui.button("Apple").drag_source(|| Fruit::Apple);

let mut basket = ui.card(|ui| {
    ui.text(format!("{} in it", inside.len()));
});
let zone = basket.drop_target::<Fruit>();
if zone.over.is_some() {
    basket.style(Style::new().border(2.0, accent));
}
if let Some((fruit, _)) = zone.dropped {
    inside.push(fruit);
}
```

Fingers and the keyboard can't do this yet, so offer another way too.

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
| To start as large as the screen (0.1.1) | `kroma::app("Notes").maximized(true)` |
| To minimize or maximize it (0.1.1) | `ui.minimize_window()`, `ui.set_maximized(true)` |

### A title bar of your own

**0.1.1:** Leave the system's away, and use anything as one. People can still drag the window by it,
click it twice, and pull the edges of the window:

```rust
kroma::app("Notes").decorations(false).run(|ui| {
    ui.margin(0.0);
    ui.bar(|ui| {
        ui.text("Notes");
        ui.spacer(); // pushes the buttons to the right
        ui.window_buttons();
    })
    .moves_window();
})
```

### Put something else into the window

**0.1.1:** `ui.window_handle()` is for packages that show a web page or a video in a window that
exists already, and for dialogs that should lie on top of it. `area()` on a control says where they
belong. Kroma draws below what they show. No such package has been tried with it yet.

## More windows

**Next version:** `ui.window` opens another window for as long as a variable of yours is true. When
someone closes it, the variable becomes false. It uses the same data as everything around it:

```rust
kroma::run("Player", move |ui| {
    if ui.button("Equalizer").clicked() {
        is_open = true;
    }
    ui.window("Equalizer", &mut is_open, |ui| {
        ui.slider("Bass", &mut bass, 0.0..=1.0);
    });
})
```

Dialogs, shortcuts, `ui.close_asked()`, `ui.window_handle()` and the rest belong to the window they
are asked in. Closing the window that the app starts with ends the app.

For more than a title, give it a `Window`:

```rust
let palette = Window::new("Colors")
    .size(180.0, 420.0)
    .position(40.0, 120.0)
    .on_top(true)
    .in_taskbar(false)
    .focused(false);
ui.window(palette, &mut is_open, |ui| { ... });
```

`App::window` does the same for the first window: `.window(|window| window.on_top(true))`.

| You want | On the `Window` | While it is open |
| --- | --- | --- |
| A place on the screen | `.position(x, y)`, `.on(&screen)` | `ui.set_window_position(&screen, x, y)` |
| A size | `.size(w, h)`, `.min_size(w, h)`, `.resizable(false)` | `ui.set_window_size(w, h)` |
| To cover a whole screen | `.covers(&screen)` | `ui.set_full_screen(true)` |
| It in front of all others | `.on_top(true)` | `ui.set_on_top(true)` |
| It to open without taking the keyboard | `.focused(false)` | `ui.focus_window()` takes it |
| No entry in the task bar | `.in_taskbar(false)` | change the `Window` |
| No frame, or no shadow around it | `.decorations(false)`, `.shadow(false)` | change the `Window` |
| It to hide and come back | `.visible(false)` | `ui.set_window_visible(true)` |
| What is behind it to show | `.transparent(true)` | |
| Clicks to go through all of it | `.click_through(true)` | `ui.set_click_through(true)` |
| Clicks to go through where nothing is drawn | `.click_through_gaps(true)` | `ui.set_click_through_gaps(true)` |
| To drag it by anything in it | | `ui.start_window_drag()`, or `.moves_window()` on a row |

What you change on the `Window` reaches it while it is open too. What you leave as it was stays as
the user has it, so a window that they moved doesn't jump back.

`ui.screens()` lists the screens, the main one first. Places and sizes are in logical pixels from the
corner of a screen, so they mean the same on screens with different scaling.

### Windows of any form

A see-through window without a frame has the form of what you draw in it:

```rust
let puck = Window::new("Puck")
    .size(120.0, 120.0)
    .decorations(false)
    .transparent(true)
    .click_through_gaps(true)
    .on_top(true);
ui.window(puck, &mut is_open, |ui| {
    ui.margin(0.0);
    ui.custom(Role::Button, "Puck").size(120.0, 120.0).draw(puck_look);
});
```

`Painter::shadow_of` draws the shadow of such a form. The
[`ruler` example](../crates/kroma/examples/ruler.rs) has a layer over the whole screen that no click
stops at, and a grip of wood that moves it.

Not every computer can show what is behind a window. `ui.is_see_through()` says whether it worked. A
layer over the whole screen should ask that and close itself, or it covers everything:

```rust
if !ui.is_see_through() {
    ui.close_window();
    return;
}
```

### What each system can do

| | Windows | Linux with X11 | Linux with Wayland | macOS |
| --- | --- | --- | --- | --- |
| More windows, hiding, sizes | Yes | Yes | Yes | Yes |
| Placing a window, and asking where it is | Yes | Yes | No, the desktop does it | Yes |
| Covering a screen | Yes | Yes | Yes | Yes, but not the menu bar |
| See-through | Yes, with Direct3D 12 | If the desktop has a compositor | Yes | Yes |
| On top | Yes | Yes | No | Yes |
| No entry in the task bar | Yes | Yes | No | The Dock shows apps, not windows |
| Opening without taking the keyboard | Yes | Yes | The desktop decides | Yes |
| Clicks through all of it | Yes | Yes | Yes | Yes |
| Clicks through where nothing is drawn | Yes | Yes | No, it takes every click | Yes |
| The shadow around it | As you say | The desktop decides | The desktop decides | As you say |

What a system can't do has no effect there, and the app goes on. On phones an app has one window, so
the variable becomes false at once.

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
