# Make it look your way

You decide how a control is drawn. Clicks, touch, the keyboard and screen readers keep working,
because they belong to the control and not to the drawing.

Parts marked with **0.1.1** are new in that version. **Next version** means that it is on `main`,
and not in a version yet.

There are four ways to change a look. Start with the first, and go further only when you need to.

<p align="center">
  <img src="../assets/looks.png" alt="One music player drawn three times: as a kitchen radio from 1962, as a receiver with lit meters from 1979, and as a computer program from 1998" width="100%" />
</p>

| You want | You write |
| --- | --- |
| Other colors, corners or fonts everywhere | `Theme::dark().accent(rgb(0xff6b35)).radius(10.0)` |
| One control to look different | `ui.button("Play").style(glass())` |
| To draw a control yourself | <code>ui.button("Play").look(&#124;paint, button&#124; { ... })</code> |
| A control that Kroma doesn't have | `ui.custom(Role::Slider, "Volume")` |

The [`looks` example](../crates/kroma/examples/looks) is the picture above. What the buttons and the
knob do is written once, and each look only says where they are and how they are drawn.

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

<p align="center">
  <img src="../assets/fonts.png" alt="A type sheet in black and red, with a list of fonts, one huge letter, nine weights and a sentence in six sizes" width="720" />
</p>

The [`fonts` example](../crates/kroma/examples/fonts) shows every font on your computer like this.
Drop a font file on it to add one.

## Text with several looks

**0.1.1:** `rich_text` takes a list of parts, and wraps as one text:

```rust
ui.rich_text([
    Span::new("Run "),
    Span::new("cargo run").font(MONOSPACE_FONT).fill(gray),
    Span::new(" and read "),
    Span::new("the guide").link("https://example.com"),
])
.selectable(true);
```

- A part can have its own color, background, font, size and weight. It can lean, be underlined or
  crossed out.
- `link` opens an address. `clickable` tells your app instead: `clicked_span()` says which part it
  was.
- `selectable(true)` works on any text. People select it with the mouse, and copy it with Ctrl+C.

For code, `highlight` colors a text field line by line. It is only asked for lines that show:

```rust
ui.text_area("Code", &mut code)
    .style(Style::new().font(MONOSPACE_FONT))
    .highlight(move |_, line| match line.find("//") {
        Some(start) => vec![(start..line.len(), quiet)],
        None => Vec::new(),
    });
```

`read_only(true)` turns a field into a log that can be read and copied.

**Next version:** the rest of what an editor for code needs:

```rust
let mut field = ui
    .text_area("Code", &mut code)
    .style(Style::new().font(MONOSPACE_FONT))
    .line_numbers(true)
    .takes_tab(true)
    .wrap(false)
    .undoable(true);
if goes_to_line {
    field.select(Selection::at(line_start));
    field.request_focus();
}
```

- `line_numbers` shows the number of each line beside it.
- `takes_tab` makes Tab indent, and Shift with Tab move lines back. Right after Escape, Tab leads to
  the next control again, for people without a mouse.
- `wrap(false)` keeps every line on one line, and people scroll across to read on.
- `undoable` lets Ctrl+Z take back what your code changes too, such as a bracket that it closes.
- `.style(Style::new().ligatures(false))` keeps signs such as `=>` apart. That works on any text.
- `selection()` says where the caret is and what is selected, in bytes from the start of the text.
  `select` changes that, and scrolls there.
- `scroll_position()` and `scroll_to` bring a file back at the place where somebody left it.

## Glass

**0.1.1:** `backdrop_blur` blurs what is behind a control. Its background has to let some of that
through:

```rust
let glass = Style::new().fill(theme.surface.alpha(0.5)).backdrop_blur(32.0).radius(16.0);
ui.card(|ui| {
    ui.text("On top of a photo");
})
.style(glass);
```

Give it to the theme, and all of a kind are glass: `Theme::dark().control("popover", glass)`.

**Next version:** the line between two panels is `"split_edge"`:
`Theme::dark().control("split_edge", Style::new().fill(color))`.

`blend(Blend::Multiply)` darkens like a colored film, `Blend::Screen` brightens like a second
projector, and `Blend::Add` is for glows. In your own drawings, use `paint.backdrop_blur` and
`paint.blended`.

Glass costs more than a plain color, because everything behind it is drawn and blurred first. A few
panels are fine. A hundred moving ones are not.

## What you can draw

A control doesn't have to be a box. In this picture everything can be clicked, even the turned
chairs:

<p align="center">
  <img src="../assets/playhouse.png" alt="A theater in pink. Curved rows of small red, purple and orange chairs face a stage with a ship, and two of them are on a turned ticket at the side" width="720" />
</p>

Its code is in the [`playhouse` example](../crates/kroma/examples/playhouse).

- **Shapes:** boxes, circles, lines, and free shapes with curves and holes. `Path::svg` reads shapes
  that you export from Figma and other design tools.
- **Lines:** any width, with round or flat ends, dashes and dots.
- **Colors:** one color, or many that flow into each other, on shapes, lines and text.
- **Shadows and glows:** under boxes, and in the next version under free shapes too, with
  `shadow_of`.
- **Pictures:** PNG and JPEG files, in a box or cut to any shape.
- **Place:** turn, resize, fade or cut off anything. `ui.at` puts it anywhere.
- **Clicks:** with `form`, only the shape itself can be clicked, so a slice of a ring is a real
  button.

## Cut a shape out of another

`cut` makes room for one shape inside another. The gap is the same all the way around, and the
corners where the two meet are soft.

```rust
let panel = Path::rounded(Area::new(0.0, 0.0, 300.0, 200.0), [24.0; 4]);
let button = Path::circle((300.0, 100.0), 40.0);
let panel = panel.cut(&button, 12.0, 18.0); // the gap, and how round the corners are
```

It is fast enough to do again in every frame, so the cut can follow something that moves. Fill the
result with a color, a photo or a shader.

## Let people drag something

`movable` lets the mouse, a finger or the arrow keys move a control. Your app decides what to do
with it. A press without a drag is still a click.

```rust
ui.at(self.place.x, self.place.y, |ui| {
    let knob = ui.custom(Role::Button, "Knob").size(80.0, 80.0).movable();
    let moved = knob.moved();
    self.place = Point::new(self.place.x + moved.x, self.place.y + moved.y);
    let knob = knob.draw(|paint: &mut Painter, knob: &State| {
        paint.circle(knob.area.center(), 40.0, knob.theme.accent);
    });
    if knob.clicked() {
        self.presses += 1;
    }
});
```

`sent_home` says when somebody pressed Home, to put it back.

## Let people type into it

**Next version:** `typed` lets a control of your own take in typing, as for a code editor. It gives
you what came since your code ran last, in the right order:

```rust
let mut page = ui.custom(Role::TextArea, "Code").size(600.0, 400.0);
for typing in page.typed() {
    match typing {
        Typing::Text(letters) | Typing::Pasted(letters) => self.put(&letters),
        Typing::Key(Key::Left, held) => self.go_left(held.shift),
        Typing::Key(Key::Enter, _) => self.put("\n"),
        Typing::Undo => self.undo(),
        _ => {}
    }
}
let page = page.takes_tab(true).caret(self.caret_area());
page.written(self.text.clone(), self.selection).draw(self.look());
```

- A held key comes again and again, as the system repeats it.
- `Typing::Composing` holds letters that the keyboard may still change, as when writing Chinese.
  Show them at the caret, and wait for `Typing::Text` before you put anything into the text.
- Say with `caret` where you draw the caret. The system puts its list of words there.
  `caret_shows` in your drawing's `State` blinks for you.
- Ask for `typed` each time your code runs. What comes while nobody asks is gone.
- With `takes_tab`, the Tab key belongs to your control. Someone without a mouse still gets out:
  **Escape, then Tab** goes on to the next control, and Escape, then Shift and Tab goes back. Say so
  in your app, as few people know.
- `ui.measure` says how large a text is, and which letter lies at a point, so a click can put the
  caret there:

  ```rust
  let measured = ui.measure(&line, &Style::new().font(MONOSPACE_FONT));
  if let Some(at) = control.held_at() {
      caret = measured.index_at(at);
  }
  ```

- `text_in_colors` writes one line in several colors, from parts such as `("let", BLUE)`.
  `text_in_styles` takes a `Style` for each part instead, which can also be bold or italic.
- `without_ligatures` keeps signs such as `=>` apart that a font for code would join.
- `written` tells screen readers the text, the selection and the caret, so they read letters, words
  and lines as the caret moves. A screen reader can move the caret too: that is `Typing::Select`.

## Bring your own shader

A shader is a small program that the graphics card runs for every pixel. Write one function in WGSL,
and fill any shape with it:

```rust
const GLOW: &str = "
    fn shade(spot: Spot) -> vec4f {
        let wave = 0.5 + 0.5 * sin(spot.place.x * 6.0 + spot.time * 2.0);
        return vec4f(values.tint.rgb * wave, 1.0);
    }
";

let shader = Shader::moving(GLOW);
ui.custom(Role::Image, "Glow").size(300.0, 200.0).draw(
    move |paint: &mut Painter, glow: &State| {
        let inputs = Inputs::new().set("tint", glow.theme.accent);
        paint.shade(&Path::rounded(glow.area, [24.0; 4]), &shader, inputs);
    },
);
```

| You want | In Rust | In the shader |
| --- | --- | --- |
| A number, a point or a color | `.set("tint", color)` | `values.tint` |
| A picture | `.image("photo", &photo)` | `photo(place)`, or `photo_soft(place, 2.0)` for a blurred one |
| What is behind the shape (0.1.1) | nothing | `backdrop(place)`, or `backdrop_soft(place, 12.0)` for a blurred one |
| Many numbers, as for waves | `.grid("waves", &grid)` | `waves(place)` |
| Movement | `Shader::moving` | `spot.time` |

- `spot.place` goes from 0 to 1 across and down the shape. `spot.point` is the same in pixels.
- A mistake never ends your app. The shape turns pink, and the terminal says what is wrong and in
  which line.
- A moving shader rests while nobody can see the window. It stands still for people who turned
  animations off in their system.
- An app without shaders pays nothing for them.

The [`leadline` example](../crates/kroma/examples/leadline) uses all of this: its photo lies behind
moving water, and its panels make way for a button that you can drag anywhere.

## What you can't draw yet

- Text with extra space between its letters, or bent along a curve
