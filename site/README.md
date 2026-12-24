# Kroma's website

```sh
cargo run
```

builds the site into `out`. Open it with any web server, such as `python3 -m http.server -d out`.
On a computer without a graphics card, a software driver such as `mesa-vulkan-drivers` draws the
pictures.

| Folder | What is in it |
| --- | --- |
| `pages` | The words. `{{code timer_1}}` puts a program on a page, and `{{picture timer_1 \| what it shows}}` its picture |
| `lessons` | The programs that the tutorials teach with, and their tests |
| `studio` | Stands in for Kroma and takes the pictures of every program instead of opening it |
| `static` | The styles, the script and the font |
| `src` | Puts it all together, and stops at dead links |

Nothing about Kroma is copied by hand. Code and pictures come from programs that compile, the
reference from the comments in Kroma's source, the status from its README or `docs` and the colors from its
default themes. So when Kroma changes, the site either follows or fails to build.

Every push to main that builds puts the site online at https://cresmarmat-an.github.io/kroma/.

To show another program, add it to `studio/Cargo.toml` with `studio-` before its name. What happens before its picture is taken is
in `studio/src/shots.rs`.

`static/inter.woff2` is the font in `crates/kroma-text/fonts`, cut down to English:

```sh
pyftsubset Inter.ttf --flavor=woff2 --output-file=inter.woff2 --layout-features=kern,liga,calt,ccmp,locl,mark,mkmk,tnum \
  --unicodes=U+20-7E,U+A0,U+A9,U+B0,U+B7,U+D7,U+2013,U+2018,U+2019,U+201C,U+201D,U+2026,U+2192
```
