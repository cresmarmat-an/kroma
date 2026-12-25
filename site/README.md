# Kroma's website

```sh
cargo run
```

builds the site into `out`. Open it with any web server, such as `python3 -m http.server -d out`.
It needs one more target, from `rustup target add wasm32-unknown-unknown`. On a computer without a
graphics card, a software driver such as `mesa-vulkan-drivers` draws the pictures.

| Folder | What is in it |
| --- | --- |
| `pages` | The words. `{{code timer_1}}` puts a program on a page, and `{{picture timer_1 \| what it shows}}` its picture |
| `lessons` | The programs that the tutorials teach with, and their tests |
| `studio` | Stands in for Kroma and takes the pictures of every program instead of opening it |
| `live` | Kroma's own `Path::cut` as a WebAssembly module, which cuts the panels in the browser |
| `static` | The styles, the scripts, the film of Leadline and the fonts |
| `src` | Puts it all together, and stops at dead links |

Nothing about Kroma is copied by hand. Code and pictures come from programs that compile, the
reference from the comments in Kroma's source, and the status from its README or `docs`. So when Kroma changes, the site either follows or fails to build.

Every push to main that builds puts the site online at https://cresmarmat-an.github.io/kroma/.

To show another program, add it to `studio/Cargo.toml` with `studio-` before its name. What happens before its picture is taken is
in `studio/src/shots.rs`.

## Panels that make way

A panel has `data-panel`, and what lies on it has `data-on`. `static/live.js` asks the module from
`live` for the outline that is left, and clips the panel to it. The gap and the softness of the
corners are `--gap` and `--lip` in `static/style.css`. Where the module can't run, a plain ring in
the color behind the panel takes the place of the cut.

## Fonts and the film

The text is in Albert Sans, from `crates/kroma/examples/leadline/fonts`, cut down to English. The
number in the middle of the color wheel is in Inter, from `crates/kroma-text/fonts`, because Kroma
draws it like that:

```sh
pyftsubset AlbertSans.ttf --flavor=woff2 --output-file=albert.woff2 --layout-features=kern,liga,ccmp,locl \
  --unicodes=U+20-7E,U+A0,U+A9,U+B0,U+B7,U+D7,U+2013,U+2018,U+2019,U+201C,U+201D,U+2026
pyftsubset Inter.ttf --flavor=woff2 --output-file=inter-numbers.woff2 --text="#0123456789abcdef"
```

`static/leadline.mp4` is a recording of the Leadline example. Its photos need the credit that is
below it on the page.
