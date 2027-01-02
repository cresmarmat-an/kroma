# Changelog

What is new in each version of Kroma. Versions that start with 0.1 only add and fix things. Version
0.2 may rename some, and this page will say how to follow.

## 0.1.2

January 2, 2027. More than one window, more for editors of text and code, and faster drawing
without a graphics card. Apps made with 0.1.1 keep building. The new windows were tried by hand on
one Windows PC, and by GitHub's computers on Windows and Linux. What nobody has tried yet is in the
[known issues](docs/known-issues.md).

### New for windows

- An app can open more than one window. `Ui::window` describes one for as long as a variable of
  yours is true, with the same data as everything around it. Every window has its own input,
  keyboard, dialogs and movement, and they share one connection to the graphics card.
- `Window` says what a window is like, and `App::window` does so for the first one: its size and
  place, the screen it is on or covers, whether it is see-through, stays on top, has an entry in
  the task bar, a frame or a shadow, takes the keyboard when it opens, or lets clicks through.
- A see-through window can let clicks through only where nothing is drawn, with
  `Window::click_through_gaps`.
- While a window is open, `set_window_position`, `set_window_size`, `set_on_top`,
  `set_click_through`, `set_window_visible` and `focus_window` change it. `screens`, `screen`,
  `window_position` and `is_see_through` tell about it.
- `Tester::windows`, `switch_to` and `close` try all that without a screen.
- `Ui::set_zoom` makes everything in a window larger or smaller, on top of the scaling of the
  screen. `Ui::zoom` says how much.
- `Ui::has_focus` says whether a window has the keyboard, and runs your code again when that
  changes, for example to save.

### New for dialogs and splits

- `Dialog` says more about a dialog than its title, and `Ui::dialog_with` shows it: without a
  heading, near the top of the window as for a list of commands, wider, or with a look of its own.
- A theme can color the edge of a split with `theme.control("split_edge", ...)`, and the one between
  two columns of a table with `"column_edge"`.

### New for controls of your own

- A control can take in typing with `Custom::typed`: letters, held keys, pasted text, what is still
  being composed, and the keys for undo and copying. `takes_tab` gives it the Tab key too, and
  Escape and then Tab still leaves it. See
  [Let people type into it](docs/looks.md#let-people-type-into-it).
- `Custom::written` tells screen readers what a control says, what is selected and where the caret
  is, so they read along as the caret moves.

### New for drawing

- `Painter::shadow_of` draws the soft shadow of a shape of any form.
- `Painter::text_in_colors` writes one text in which every part has its own color, such as a line of
  code.
- `Painter::text_in_styles` does the same for parts that are also bold, lean to the right, or have
  another font or size.
- `ruler` is a new example: a reading ruler that dims the screen around the lines you read. It has
  a see-through layer that no click stops at, and a wooden grip that is its own window.

### New for shortcuts

- `Ui::repeating_shortcut` counts again and again while its keys are held, for small steps such as
  zooming. `Ui::shortcut` still counts once.
- Shortcuts with Ctrl and Alt work, such as `"Ctrl+Alt+S"`. They never arrived before, because the
  right Alt key of many keyboards counts as both. Keys that write a letter that way still do.
  `Ui::modifiers` tells about the two together as well.
- Ctrl+Shift+C, V and X reach an app that asks for them while a text has the keyboard. Without such
  an app, they copy, paste and cut as before.
- Shortcuts with the arrow keys up and down and with Page Up and Page Down work while a
  `text_field` has the keyboard, so a list below a search can use them. A `text_area` keeps them.

### New for text

- `Ui::measure` and `Ui::measure_wrapped` say how large a text is before anything is drawn. The
  answer also tells which letter lies at a point, and where a letter is.
- Screen readers now follow the caret and the selection in text fields and text areas, and can move
  them.
- Enter goes on breaking lines in a `text_area` while it is held.
- A `text_area` can show line numbers, indent with Tab, and keep long lines on one line, with
  `line_numbers`, `takes_tab` and `wrap`. See [Text with several looks](docs/looks.md#text-with-several-looks).
- `undoable` lets Ctrl+Z take back what your code changes in a text too.
- `selection`, `select`, `scroll_position` and `scroll_to` read and set the place in a text.
- `Style::ligatures` and `Painter::without_ligatures` keep signs such as `=>` apart, which fonts for
  code join into one.
- No line shows any more between two selected rows of a text.

### New for tests

- `Tester::wait` runs your code again when `Ui::wake_after` asked for it.

### Faster

- Large areas of one color, such as the background of a window, take much less work to paint. Where
  there is no graphics card, a 1440 by 900 window that scrolls code went from 127 to 180 pictures a
  second here.
- Long texts in a `text_area` are compared less often. One with 50,000 lines scrolls from 68 up to
  117 pictures a second here, without a graphics card.
- A blinking caret takes about half the work it took, or less, where there is no graphics card. It
  still draws the whole window again each time, and stops after 11 seconds without typing.

### Fixed

- `Tester::key` ignored the keys that were on `Tester::hold`.
- `Ui::margin` did nothing when the theme gives all windows a padding of its own.
- A window that is to start maximized did not on Linux with X11.
- `Ui::wake_after` came late while something else in the window moved, and not at all while the
  window was minimized.
- What was dragged stood still once the mouse was outside the window, on Linux with X11.
- A key that was held in another program no longer counts in a window that then gets the keyboard.
- A tab in a text was drawn as an empty box. It is now blank up to the next stop, which is after
  every fourth letter.
- A quick click on a control that can be dragged was lost when it was over before the next frame.
  `held_at` now always sees it.

## 0.1.1

December 28, 2026. One bug fixed, and a lot of things that were missing. Apps made with 0.1.0
keep building. The number after each change leads to its issue on GitHub.

### Fixed

- The edge between two panels could be dragged past the window and then not be caught again. It now
  stays where both panels have room, also when the window gets smaller. Two clicks put it back, and
  Home and End move it all the way ([#1](https://github.com/cresmarmat-an/kroma/issues/1)).
- Long texts are fast. With 5,000 lines in a `text_area`, typing takes about a fifth of the time it
  took, and scrolling less than a tenth. Undo keeps only what changed ([#3](https://github.com/cresmarmat-an/kroma/issues/3)).

### New for layouts

- `split_with` shares the window by a number of pixels or by a part of it. `Split::thin` leaves no
  gap, and `Split::smallest` says how narrow each side may get ([#1](https://github.com/cresmarmat-an/kroma/issues/1)).
- `wrap(false)` keeps a row on one line, `min_size` works on containers, and `bar` is a toolbar that
  shortens its words before its buttons ([#2](https://github.com/cresmarmat-an/kroma/issues/2)).
- `dialog_sized` makes a dialog as wide as you like, and `branch_open` lets your app fold a branch
  of a tree ([#8](https://github.com/cresmarmat-an/kroma/issues/8)).
- `popover` shows a small panel beside a control, with anything in it ([#6](https://github.com/cresmarmat-an/kroma/issues/6)).

### New for text

- `rich_text` mixes colors, weights, sizes, fonts, lines and links in one text ([#3](https://github.com/cresmarmat-an/kroma/issues/3)).
- `selectable` lets people select and copy text that isn't in a field ([#3](https://github.com/cresmarmat-an/kroma/issues/3)).
- `highlight` colors the lines of a `text_area`, as for code, and `read_only` keeps it as it is ([#3](https://github.com/cresmarmat-an/kroma/issues/3)).
- `submit_on_enter` makes Enter send a message, and Shift with Enter break the line ([#8](https://github.com/cresmarmat-an/kroma/issues/8)).

### New for input

- `request_focus` gives a control the keyboard, `ui.modifiers()` says which keys are held, and your
  own controls can hear sideways scrolling and the middle mouse button ([#7](https://github.com/cresmarmat-an/kroma/issues/7)).
- `drag_source` and `drop_target` let people drag something onto something else ([#6](https://github.com/cresmarmat-an/kroma/issues/6)).
- `pasted_text` and `pasted_image` hear Ctrl+V outside a text field, and pictures anywhere ([#9](https://github.com/cresmarmat-an/kroma/issues/9)).

### New for the window

- `decorations(false)` leaves the system's title bar out. `window_buttons` and `moves_window` make
  your own. Apps can also start maximized, and minimize or maximize their window ([#5](https://github.com/cresmarmat-an/kroma/issues/5)).
- `window_handle` lets other packages put something into the window, such as a web page ([#6](https://github.com/cresmarmat-an/kroma/issues/6)).

### New for looks

- `backdrop_blur` makes frosted glass. Shaders can look at what is behind them, for glass that bends
  the light ([#4](https://github.com/cresmarmat-an/kroma/issues/4)).
- `Blend::Multiply`, `Screen` and `Add` mix colors with what is behind them ([#4](https://github.com/cresmarmat-an/kroma/issues/4)).

## 0.1.0

The first version. It is stable on Windows and Linux. Macs, Android and iPhones are previews.
[Known issues](docs/known-issues.md) lists what doesn't work yet.

### Build a window

- A whole app is one function that describes its window. Your data stays in plain variables.
- Text, headings, links, buttons, switches, tick boxes, sliders, progress bars and pictures.
- Fields for a line of text, for many lines, for numbers and for passwords.
- Menus with submenus, menus for the right mouse button, drop-down lists, dialogs, tabs, and a few
  words that show beside a control.
- Trees that fold, panels with an edge to drag, and tables of any length with columns that sort.
- Rows, columns, cards and places of your own, which share the room between them.
- Areas that scroll by wheel, finger, keyboard and handle, and lists of any length.
- Shortcuts such as Ctrl+S, files dropped on the window, a question before it closes, full screen,
  and a way to wake it from another thread.

### Make it look your way

- Themes for the whole app or for a part of it, and a style for a single control.
- Any control can be drawn by your own code, in any shape, and only that shape reacts to the mouse.
- Curves, strokes, dashes, gradients, shadows, turned drawings and icons from SVG paths.
- `Path::cut` makes a panel give way for whatever lies on it, with the same gap all around.
- Shaders of your own, for moving water and the like.
- Controls that people can drag, with the mouse, a finger or the arrow keys.
- Your own fonts, added at the start or while the app runs, beside the one that is built in.
- Nine examples, each with a look of its own: a dive planner, a ticket office, an editor for pixel
  animations, a weather log, a music player from three decades, a type sheet and more.

### For everybody who uses it

- Every control works with the mouse, touch, keyboard and screen readers.
- Hovering, pressing and switching blend by themselves, or not at all if you say so.
- An app where nothing changes sleeps, and uses no processor time.
- An app goes on by itself when the graphics driver stops or is updated.

### For your tests

- `Tester` runs an app without a window. It clicks, drags and types, reads what is on the screen,
  takes pictures, and says whether something still moves.
