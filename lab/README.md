# Lab

Throwaway screens for checks that need a person's eyes and fingers. Nothing in here is part of
Kroma, and each check goes away once Kroma has a real version of it.

- **On a PC:** `cargo run --release` shows small text in two fonts and one counter with two
  buttons that look nothing alike.
- **What windows can do on a PC:** `cargo run --release --bin kroma-window-check` opens a ring of
  glass that stays in front and a film that lets clicks through, asks what you see, and ends with a
  text to copy.
- **Keys on Windows:** `tools/try-keys.ps1` presses keys of an American and a German keyboard in
  `kroma-keys` and looks at what it hears. CI does that, and no person has to.
- **On a phone:** `android/build.sh` makes an APK with a typing field, four pads to hold at once
  and the same counter. It needs the Android SDK and NDK, and no Gradle.

Ready-made builds of all of them are attached to every run of the CI workflow.
