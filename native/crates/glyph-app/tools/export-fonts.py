import sys
import tempfile
from pathlib import Path

from fontTools.merge import Merger, Options
from fontTools.ttLib import TTFont

source = Path(sys.argv[1]) / "node_modules" / "@fontsource"
target = Path(sys.argv[2])

GEIST_SUBSETS = ["latin", "latin-ext", "cyrillic", "cyrillic-ext", "vietnamese"]
MONO_SUBSETS = [*GEIST_SUBSETS, "greek"]
WEIGHT_NAMES = {400: "Regular", 500: "Medium", 600: "SemiBold", 700: "Bold"}
FACES = [
    ("geist", "Geist", GEIST_SUBSETS, [400, 500, 600, 700], ["normal", "italic"]),
    ("jetbrains-mono", "JetBrains Mono", MONO_SUBSETS, [400, 500, 600, 700], ["normal", "italic"]),
]


def style_name(weight, style):
    if style == "normal":
        return WEIGHT_NAMES[weight]
    return "Italic" if weight == 400 else f"{WEIGHT_NAMES[weight]} Italic"


def rename(font, family, weight, style):
    subfamily = style_name(weight, style)
    basic = {"Regular", "Bold", "Italic", "Bold Italic"}
    legacy_family = family if subfamily in basic else f"{family} {WEIGHT_NAMES[weight]}"
    legacy_style = subfamily if subfamily in basic else ("Italic" if style == "italic" else "Regular")
    names = font["name"]
    names.names = [record for record in names.names if record.nameID in (0, 13, 14)]
    values = {
        1: legacy_family,
        2: legacy_style,
        3: f"{family} {subfamily}",
        4: f"{family} {subfamily}",
        6: f"{family.replace(' ', '')}-{subfamily.replace(' ', '')}",
        16: family,
        17: subfamily,
    }
    for name_id, value in values.items():
        names.setName(value, name_id, 3, 1, 0x409)
        names.setName(value, name_id, 1, 0, 0)
    table = font["OS/2"]
    table.usWeightClass = weight
    selection = table.fsSelection & ~0b1100001
    if style == "italic":
        selection |= 1
    if weight == 700:
        selection |= 1 << 5
    if style == "normal" and weight == 400:
        selection |= 1 << 6
    table.fsSelection = selection
    font["head"].macStyle = (1 if weight == 700 else 0) | (2 if style == "italic" else 0)


def merge(package, subsets, weight, style, directory):
    paths = []
    for subset in subsets:
        path = source / package / "files" / f"{package}-{subset}-{weight}-{style}.woff2"
        if not path.exists():
            raise SystemExit(f"missing {path}")
        font = TTFont(path)
        font.flavor = None
        unpacked = Path(directory) / f"{subset}.ttf"
        font.save(unpacked)
        paths.append(str(unpacked))
    options = Options(drop_tables=["DSIG", "STAT"])
    return Merger(options=options).merge(paths)


target.mkdir(parents=True, exist_ok=True)
for package, family, subsets, weights, styles in FACES:
    for weight in weights:
        for style in styles:
            with tempfile.TemporaryDirectory() as directory:
                font = merge(package, subsets, weight, style, directory)
                rename(font, family, weight, style)
                name = f"{family.replace(' ', '')}-{style_name(weight, style).replace(' ', '')}.ttf"
                font.save(target / name)
                print(name, (target / name).stat().st_size, len(font.getBestCmap()))
    licence = (source / package / "LICENSE").read_text()
    (target / f"{family.replace(' ', '')}-OFL.txt").write_text(licence)
