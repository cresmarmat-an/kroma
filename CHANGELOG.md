# Changelog

What is new in each version of Kroma. Versions that start with 0.1 only add and fix things. Version
0.2 may rename some, and this page will say how to follow.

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
