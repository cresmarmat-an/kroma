# Known issues

What doesn't work yet in version 0.1, and what to do about it. If you find something that isn't
here, please [open an issue](https://github.com/cresmarmat-an/kroma/issues).

## On every system

| What | Until it works |
| --- | --- |
| No dialogs of the system for opening and saving files | Add the [`rfd`](https://crates.io/crates/rfd) package. [How to](apps.md#open-and-save-files) |
| A text area with more than about 20,000 lines takes a second or longer to open | Show a part of it, or read it line by line into a list |
| Text in a field has one font and one size. Only its [colors](looks.md#text-with-several-looks) can differ | |
| A selection stays in one text, and is made with a mouse, not with a finger | Put what belongs together in one text, and offer a button that calls `ui.copy` on phones |
| Dragging one thing onto another works with a mouse, not with a finger or the keyboard | Offer a menu too |
| Text can be shown from right to left, but the rest of the window doesn't turn around | |
| Each blink of a caret draws the whole window again. That only matters without a graphics card, and it stops after 11 seconds | |
| A list taller than about 16 million pixels scrolls in small jumps | Show a part of it, or let people search |
| No 3D views | [Shaders](looks.md#bring-your-own-shader) can do some of it |
| Pictures are PNG and JPEG files | Turn others into pixels yourself, and use `Image::from_rgba` |

## Windows

- **See-through windows** need Direct3D 12, which nearly every PC with Windows 10 or 11 has. On one
  that draws with OpenGL, such a window gets an ordinary background, and `ui.is_see_through()` says
  so.
- **Tried by hand on one PC:** the new windows of 0.1.2 worked on a computer with Intel HD Graphics
  520 and one screen. See-through ones, dragging, staying on top, the task bar and clicks that go
  through were all right, at 60 pictures a second. Two screens with different scaling were only
  tried in calculations, not on a desk.
- **Screen readers:** the tests check what Kroma tells them, but nobody has listened to an app with
  Narrator or NVDA yet.

A program that you download may get a warning from Windows, because it isn't signed. That is the
same for every program without a certificate, whatever it is made with.

## Linux

- **Tests that draw crashed on one computer.** On December 24, 2026, the tests that take pictures
  ended with a memory error (SIGSEGV) in two of three runs on GitHub's Linux computers. Those have
  no graphics card and use a slow stand-in, Mesa's lavapipe 26.2.4. Since then all tests of a
  program share one connection to the graphics driver, and the crash hasn't come back in 15 runs.
  It never happened here in hundreds of tries with the same version, and a memory checker found
  nothing, so the cause isn't proven. Apps weren't affected: they have only one connection anyway.
  Every change to Kroma now draws these pictures 20 times on the same kind of computer.
- **Windows on Wayland** can't be placed, kept on top or left out of the task bar, and can't say
  where they are, because Wayland lets no program do that. With X11 all of it works. The
  rest was tried on one Wayland desktop, Weston. The [table](apps.md#what-each-system-can-do) has the details.
- **The title bar on GNOME with Wayland** comes from Kroma's window library, because GNOME leaves it
  to the app. It may look a little different from the ones beside it.
- **Pictures from the clipboard on Wayland** come through the bridge that Wayland has for older
  programs. Most desktops have it. This hasn't been tried on a real Wayland desktop yet. With X11,
  pasting pictures works.
- **A Linux without a desktop,** such as a server or a container, may lack a library that every
  desktop has. If an app says that `libxkbcommon-x11.so` could not be loaded, install
  `libxkbcommon-x11-0` (Debian and Ubuntu) or `libxkbcommon-x11` (Fedora and Arch).
- **Without movement:** Kroma can't see yet when you turned animations off in the desktop's settings.

## macOS (preview)

- Apple chips: a test app opens, draws, and takes clicks and typing. All tests pass.
- Intel chips aren't proven yet. Kroma builds for them, and the tests that don't draw pass. The one
  Intel Mac at hand, a virtual one from GitHub, stops answering when the drawing tests start.
- An app isn't packed into an `.app` for you.
- Pasting pictures, title bars of your own, and more than one window are built and checked, but
  nobody has tried them by hand on a Mac yet. The same goes for VoiceOver, which reads the window to
  people who can't see it.

## Android (preview)

- A test app opens, draws and takes typed text in an emulator. It hasn't run on a real phone.
- Screen readers can't read the window yet.
- Text can be pasted, but no pictures yet.
- There is no template for a new project yet. The [phone check](../lab/android) shows how one is
  built.
- An app has to have `android:stateNotNeeded="true"` in its manifest. Without it, Android may not
  open it again after the phone changes its look or its language.

## iPhone and iPad (preview)

- A test app builds, installs and starts in Apple's simulator, but it can't draw there. The
  graphics library that Kroma uses, wgpu 31, leaves the simulator out, or ends the app while it
  tries out a feature that the simulator doesn't have.
- It hasn't run on a real iPhone or iPad.

## The web

Kroma doesn't run in a browser yet.
