"""Regenerate the map renderer's R8 atlas from the Store SVGs (rsvg-convert + ImageMagick)."""
from pathlib import Path
import subprocess

root = Path(__file__).resolve().parents[1]

# (SVG name, style). Atlas cells are style - 10.
SOURCES = [
    ("moon_rabbit", 10),
    ("war_ravens", 11),
    ("heraldic_lions", 12),
    ("elephant", 13),
    ("wolf", 14),
    ("tiger", 15),
    ("jaguar", 16),
    ("spider", 17),
    ("octopus", 18),
    ("shark", 19),
    ("butterfly", 20),
    ("hummingbird", 21),
    ("stag", 22),
    ("chameleon", 23),
    ("boar", 24),
    ("serpent", 25),
    ("death_march", 26),
    ("golden_empire", 27),
    ("spartan", 28),
    ("black_eclipse", 29),
    ("sakura", 30),
    ("ronin", 31),
    ("royal_flush", 32),
    ("toxic", 33),
    ("frostborn", 34),
    ("all_seeing", 35),
    ("black_flag", 36),
    ("sweetheart", 37),
]
ATLAS_WIDTH = 1024

atlas = bytearray(ATLAS_WIDTH * 128)
# Reserve the last cell for the smaller fleur-de-lis between crowns.
cells = [(name, style - 10, None) for name, style in SOURCES]
cells.append(("golden_empire", 31, "lily"))
for name, cell, symbol in cells:
    band, column = divmod(cell, ATLAS_WIDTH // 64)
    svg = root / "assets" / "art" / "skins" / f"{name}.svg"
    export = ["--export-id", symbol] if symbol else []
    png = subprocess.check_output(["rsvg-convert", *export, "-w", "56", "-h", "56", svg])
    if name == "war_ravens":
        # The supplied crow is colored; its outline comes from its darkness, not from its alpha.
        mask_args = ["-background", "white", "-alpha", "remove", "-colorspace", "gray",
                     "-level", "59%,86%", "-negate"]
    else:
        mask_args = ["-alpha", "extract"]
    mask = subprocess.check_output(
        ["magick", "png:-", *mask_args, "-depth", "8", "gray:-"], input=png
    )
    assert len(mask) == 56 * 56
    for row in range(56):
        offset = (band * 64 + row + 4) * ATLAS_WIDTH + column * 64 + 4
        atlas[offset:offset + 56] = mask[row * 56:(row + 1) * 56]

(root / "sow-render" / "src" / "map_renderer" / "territory_skins.r8").write_bytes(atlas)
