"""Makes the tiny fonts in crates/kroma-text/fonts/test. They need no license of anyone else.

Every letter is a plain block, so a test can tell the fonts apart by size alone. Needs fonttools:
    python3 -m pip install fonttools
    python3 tools/test-fonts.py
"""

from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib.tables.TupleVariation import TupleVariation

FOLDER = Path(__file__).parent.parent / "crates/kroma-text/fonts/test"
UNITS = 1000
TALL = 700


def block(width, lean=0):
    """A box with a small gap on both sides, whose top is moved to the right by `lean`."""
    pen = TTGlyphPen(None)
    pen.moveTo((50, 0))
    pen.lineTo((50 + lean, TALL))
    pen.lineTo((width - 50 + lean, TALL))
    pen.lineTo((width - 50, 0))
    pen.closePath()
    return pen.glyph()


def font(family, style, letters, width, lean=0, bolder=None):
    """`bolder` is how much wider the letters are at weight 900 in a font that can vary."""
    names = {letter: f"uni{ord(letter):04X}" for letter in letters}
    order = [".notdef", *names.values()]
    builder = FontBuilder(UNITS, isTTF=True)
    builder.setupGlyphOrder(order)
    builder.setupCharacterMap({ord(letter): name for letter, name in names.items()})
    glyphs = {name: block(width, lean) for name in order}
    glyphs[names[" "]] = TTGlyphPen(None).glyph()
    builder.setupGlyf(glyphs)
    builder.setupHorizontalMetrics({name: (width, 50) for name in order})
    builder.setupHorizontalHeader(ascent=800, descent=-200)
    builder.setupNameTable({"familyName": family, "styleName": style})
    italic = style == "Italic"
    builder.setupOS2(
        sTypoAscender=800,
        sTypoDescender=-200,
        usWinAscent=800,
        usWinDescent=200,
        usWeightClass=400,
        fsSelection=0x01 if italic else 0x40,
    )
    builder.setupPost(italicAngle=-12 if italic else 0)
    builder.font["head"].macStyle = 0x02 if italic else 0
    if bolder:
        vary(builder, [name for name in order if name != names[" "]], bolder)
    file = FOLDER / f"{family} {style}.ttf".replace(" ", "")
    builder.save(file)
    print(f"{file.name}: {file.stat().st_size} bytes")


def vary(builder, names, bolder):
    """Lets letters grow to the right as the weight goes from 400 to 900."""
    builder.setupFvar([("wght", 400, 400, 900, "Weight")], [])
    corners = [(0, 0), (0, 0), (bolder, 0), (bolder, 0)]
    # The format adds four points that hold the space around a letter: left, right, top, bottom.
    space = [(0, 0), (bolder, 0), (0, 0), (0, 0)]
    builder.setupGvar({name: [TupleVariation({"wght": (0, 1, 1)}, corners + space)] for name in names})


FOLDER.mkdir(parents=True, exist_ok=True)
ASCII = [chr(code) for code in range(32, 127)]
font("Kroma Test Wide", "Regular", ASCII, 1000)
font("Kroma Test Wide", "Italic", ASCII, 1200, lean=150)
font("Kroma Test Few", "Regular", [" ", "a", "b"], 800)
font("Kroma Test Vary", "Regular", ASCII, 500, bolder=300)
