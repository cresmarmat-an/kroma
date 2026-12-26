# Bench

The same counter in Kroma, egui, iced, Slint and GPUI, each written the short way its own guide
shows, with the same window size and the same release settings. Run it yourself:

```sh
for name in kroma egui iced slint gpui; do (cd $name && cargo build --release); done
./measure.py */target/release/counter-*
```

Measured on December 24, 2026, on Linux with X11, on a rented 4-core computer with no graphics
card. All five drew on the processor, so expect other numbers on a real PC. Differences of a few
milliseconds or megabytes are noise. Kroma was measured again on December 26 for version 0.1.0, and
only its size and its crates changed.

| | Kroma 0.1 | egui 0.38 | iced 0.14 | Slint 1.19 | GPUI 0.3 |
| --- | --- | --- | --- | --- | --- |
| Lines of app code | 9 | 13 | 28 | 15 | 45 |
| First letters on screen | 77 ms | 86 ms | 97 ms | 98 ms | 118 ms |
| Processor time in 10 s at rest | 0 ms | 0 ms | 0 to 10 ms | 0 ms | 0 to 30 ms |
| Memory of its own | 36 MB | 38 MB | 37 MB | 49 MB | 45 MB |
| Program size | 12.7 MB | 15.2 MB | 10.9 MB | 15.9 MB | 19.6 MB |
| Outside crates on Windows | 139 | 180 | 165 | 249 | 259 |
| Outside crates on Linux | 239 | 281 | 243 | 348 | 441 |

Lines leave out blanks, comments and the window size. Crates count each version once, with
default features, and include build scripts.

These are the numbers of a counter. The others have far more controls, years of use and people
who fix what breaks, and no table shows that.

`busy` times one frame of a Kroma window with 5,000 visible elements, without the GPU's part:
3.6 ms for half the frames and 3.8 ms for 99% of them, on the same computer.
