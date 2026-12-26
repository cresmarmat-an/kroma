# Licenses

You can use Kroma in any app, also in one that you sell or keep closed.

## What belongs with your app

| Part | License | What it asks for |
| --- | --- | --- |
| Kroma | [MIT](../LICENSE) | Keep its license text with your app |
| Inter, the font inside Kroma | [SIL Open Font License](../crates/kroma-text/fonts/OFL.txt) | Keep its license text with your app, and don't sell the font by itself |
| The outside packages that Kroma uses | MIT, Apache 2.0, BSD, ISC, Zlib and Unicode | Keep their license texts with your app |

None of them asks you to publish your own code. A page like "About" or a text file beside your
program is a good place for the texts. [`cargo-about`](https://crates.io/crates/cargo-about) collects them
for every package in your app, not only for Kroma's:

```sh
cargo install cargo-about --features cli
cargo about init
cargo about generate about.hbs > licenses.html
```

It can't see fonts, so add Inter's text yourself.

## In the examples

The examples have fonts and photos of their own. They aren't part of Kroma, and your app only gets
them if you copy them.

| Example | What | License |
| --- | --- | --- |
| `leadline` | Three photos | [Creative Commons, each with its own terms](../crates/kroma/examples/leadline/photos/CREDITS.md) |
| `leadline` | Albert Sans | [SIL Open Font License](../crates/kroma/examples/leadline/fonts/OFL.txt) |
| `playhouse`, `hopper` | Sofia Sans | [SIL Open Font License](../crates/kroma/examples/playhouse/fonts/OFL.txt) |
| `weather` | Courier Prime | [SIL Open Font License](../crates/kroma/examples/weather/fonts/OFL.txt) |
| `looks` | Oswald and Silkscreen | SIL Open Font License, [Oswald](../crates/kroma/examples/looks/fonts/OFL-Oswald.txt) and [Silkscreen](../crates/kroma/examples/looks/fonts/OFL-Silkscreen.txt) |
| `fonts` | Bodoni Moda | [SIL Open Font License](../crates/kroma/examples/fonts/files/OFL.txt) |
