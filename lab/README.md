# Lab

Throwaway screens for checks that need a person's eyes and fingers. Nothing in here is part of
Kroma, and each check goes away once Kroma has a real version of it.

- **On a PC:** `cargo run --release` shows small text in two fonts and one counter with two
  buttons that look nothing alike.
- **On a phone:** `android/build.sh` makes an APK with a typing field, four pads to hold at once
  and the same counter. It needs the Android SDK and NDK, and no Gradle.

Ready-made builds of both are attached to every run of the CI workflow.
