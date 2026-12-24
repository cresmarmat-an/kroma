# Built-in font

`Inter.ttf` is [Inter](https://github.com/rsms/inter), used under the SIL Open Font License in `OFL.txt`.

It was made smaller from the variable font in Google Fonts, keeping weights 400 to 700:

```sh
fonttools varLib.instancer "Inter[opsz,wght].ttf" opsz=14 wght=400:700 -o Inter.ttf
```
