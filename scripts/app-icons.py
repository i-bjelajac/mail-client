#!/usr/bin/env python3
"""The app icon and its alternates (Settings › Appearance › App Icon), and the pictures
made from them.

The icon is an Icon Composer document, assets/AppIcon.icon, with a Default (light), a Dark
and a Tinted look: a plain envelope, one white shape drawn here (`envelope_svg`), on a
gradient. The alternates are the Alternate app icons grid in Figma: each one a single
1024 px picture.

    scripts/app-icons.py                  # write icon.json and render the pictures
    scripts/app-icons.py --import <dir>   # also the alternates, from a Figma export

An export is a folder holding each alternate as <key>.png (1024 px, square, opaque). They
are not kept in the repository: without --import only the default is rendered again.

Rendering needs Xcode's Icon Composer (ictool) and ImageMagick. It writes:
  assets/app-icons/<key>.png (nimbra-light, nimbra-dark too)  the Dock pictures (512 px, the
                                                            icon 412 px, the Dock's margin)
  assets/app-icon.png, app-icon-dark.png                    Settings › About (192 px)
  assets/app-icon[-dark]-36.png, -56.png                    small, in the app
  .github/assets/icon-light.png, icon-dark.png              the README (256 px)
  assets/windows/nimbra.ico                                 Windows (16 to 256 px)
  .github/assets/app-icon-512.png                           listings (512 px, a shadow)
assets/tray-macos.png, the menu bar's and the widgets' (the envelope alone, in black, 40 px
wide in 48 by 36), was drawn from the same shape. Linux's are made by scripts/linux-icons.sh, from the same document.
"""

import argparse
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BASE = ROOT / "assets/AppIcon.icon"
OUT = ROOT / "assets/app-icons"
ICTOOL = Path(
    "/Applications/Xcode.app/Contents/Applications/Icon Composer.app"
    "/Contents/Executables/ictool"
)
SIZE = 512
# The icon itself, centred in SIZE: the margin every Dock icon has (824 of 1024).
BODY = 412

# The default's backgrounds (top, bottom) and its envelope's colour, in each look.
DEFAULT_BG = {"light": ("#8B7CFF", "#5340D6"), "dark": ("#2B2842", "#14121D")}
ENVELOPE = {"light": "#FFFFFF", "dark": "#B8AEFF"}
# The alternates, in the order Settings shows them (src/app_icon.rs).
THEMES = ["daybreak", "borealis", "ember", "tide", "graphite", "paper", "full-moon",
          "synthwave", "sakura", "spectrum", "luxe", "blue-moon", "lunar-tide", "starlight"]

# The envelope on the 1024 px canvas: its box, its corners' radius, how deep its flap's fold
# comes down, where the fold meets the sides, and the width of the gap that draws it.
LEFT, TOP, RIGHT, BOTTOM, CORNER = 202, 292, 822, 732, 84
FOLD_SIDE, FOLD_TIP, GAP = 336, 556, 44


def srgb(hex_colour):
    r, g, b = (int(hex_colour[i:i + 2], 16) / 255 for i in (1, 3, 5))
    return f"srgb:{r:.5f},{g:.5f},{b:.5f},1.00000"


def gradient(top, bottom):
    return {"linear-gradient": [srgb(top), srgb(bottom)],
            "orientation": {"start": {"x": 0.5, "y": 0}, "stop": {"x": 0.5, "y": 1}}}


def envelope_svg():
    """The envelope: its flap and its body, two filled shapes with a gap between them. No
    strokes: Icon Composer fills an open stroke as a closed shape."""
    from math import hypot, sqrt
    middle = (LEFT + RIGHT) / 2
    slope = (FOLD_TIP - FOLD_SIDE) / (middle - LEFT)
    half = GAP / 2 * hypot(1, slope)  # the gap's half, measured straight down
    cx, cy = LEFT + CORNER, TOP + CORNER

    def on_corner(offset):
        """Where the fold, moved down by `offset`, crosses the top left corner."""
        a = 1 + slope ** 2
        k = FOLD_SIDE + offset - slope * LEFT - cy
        b = slope * k - cx
        x = (-b - sqrt(b * b - a * (cx * cx + k * k - CORNER ** 2))) / a
        return x, slope * x + k + cy

    def tip(offset, soft):
        """The fold's tip, rounded `soft` px to each side."""
        y = FOLD_TIP + offset
        return (f"L{middle - soft:.1f} {y - soft * slope:.1f}"
                f"Q{middle:.1f} {y:.1f} {middle + soft:.1f} {y - soft * slope:.1f}")

    (fx, fy), (bx, by) = on_corner(-half), on_corner(half)
    arc, across = f"A{CORNER} {CORNER} 0 0 1", LEFT + RIGHT
    flap = (f"M{fx:.1f} {fy:.1f}{tip(-half, 46)}L{across - fx:.1f} {fy:.1f}"
            f"A{CORNER} {CORNER} 0 0 0 {RIGHT - CORNER} {TOP}H{LEFT + CORNER}"
            f"A{CORNER} {CORNER} 0 0 0 {fx:.1f} {fy:.1f}Z")
    body = (f"M{bx:.1f} {by:.1f}{tip(half, 46)}L{across - bx:.1f} {by:.1f}"
            f"{arc} {RIGHT} {cy}V{BOTTOM - CORNER}{arc} {RIGHT - CORNER} {BOTTOM}"
            f"H{LEFT + CORNER}{arc} {LEFT} {BOTTOM - CORNER}V{cy}{arc} {bx:.1f} {by:.1f}Z")
    return ('<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" '
            f'viewBox="0 0 1024 1024" fill="none"><path d="{flap}{body}" fill="#FFFFFF"/></svg>\n')


# icon.json

def group(name, layers):
    return {"name": name, "layers": layers,
            "shadow": {"kind": "none", "opacity": 0.5},
            "translucency": {"enabled": False, "value": 0.5}}


def default_document():
    """The default: the envelope on its gradient, white in Clear and Tinted."""
    envelope = {"name": "envelope", "image-name": "envelope.svg", "glass": False,
                "fill-specializations": [
                    {"value": {"solid": srgb(ENVELOPE["light"])}},
                    {"appearance": "dark", "value": {"solid": srgb(ENVELOPE["dark"])}},
                    {"appearance": "tinted", "value": {"solid": "extended-gray:1.00000,1.00000"}}]}
    return {"fill-specializations": [{"value": gradient(*DEFAULT_BG["light"])},
                                     {"appearance": "dark", "value": gradient(*DEFAULT_BG["dark"])}],
            "groups": [group("Envelope", [envelope])],
            "supported-platforms": {"squares": "shared"}}


def alternate_document(doc, picture):
    """An alternate as a throwaway Icon Composer document: its picture, edge to edge, one
    look in every appearance. Icon Composer gives it the system's shape and edge."""
    (doc / "Assets").mkdir(parents=True)
    shutil.copyfile(picture, doc / "Assets/art.png")
    art = {"name": "art", "image-name": "art.png", "glass": False}
    (doc / "icon.json").write_text(json.dumps(
        {"groups": [group("Art", [art])], "supported-platforms": {"squares": "shared"}},
        indent=2) + "\n")


# Rendering

def ictool(doc, out, body, rendition="Default"):
    """Icon Composer's picture of `doc`, `body` px, edge to edge."""
    subprocess.run([str(ICTOOL), str(doc), "--export-image", "--output-file", str(out),
                    "--platform", "macOS", "--rendition", rendition,
                    "--width", str(body), "--height", str(body), "--scale", "1"],
                   check=True, stdout=subprocess.DEVNULL)


def render(doc, out, size, body, rendition="Default"):
    """`doc` at `body` px, centred in a `size` px transparent picture."""
    ictool(doc, out, body, rendition)
    subprocess.run(["magick", str(out), "-background", "none", "-gravity", "center",
                    "-extent", f"{size}x{size}", "-strip", f"PNG32:{out}"], check=True)


def render_extras(scratch):
    # Settings › About: the icon edge to edge, light and dark.
    render(BASE, ROOT / "assets/app-icon.png", 192, 192)
    render(BASE, ROOT / "assets/app-icon-dark.png", 192, 192, "Dark")
    for look, dark in (("Default", ""), ("Dark", "-dark")):
        for size in (36, 56):
            render(BASE, ROOT / f"assets/app-icon{dark}-{size}.png", size, size, look)
        render(BASE, ROOT / f".github/assets/icon{dark or '-light'}.png", 256, 256, look)
    # Windows: every size from one large picture, with a hair of margin like the old one.
    big = scratch / "windows.png"
    render(BASE, big, 256, 248)
    frames = []
    for s in (256, 128, 64, 48, 32, 24, 16):
        f = scratch / f"ico-{s}.png"
        subprocess.run(["magick", str(big), "-filter", "Lanczos", "-resize", f"{s}x{s}",
                        f"PNG32:{f}"], check=True)
        frames.append(str(f))
    subprocess.run(["magick", *frames, str(ROOT / "assets/windows/nimbra.ico")], check=True)
    # Listings: the dark icon on a soft shadow.
    listing = scratch / "listing.png"
    ictool(BASE, listing, 432, "Dark")
    subprocess.run(["magick", str(listing), "(", "+clone", "-background", "black",
                    "-shadow", "35x10+0+6", ")", "+swap", "-background", "none", "-layers",
                    "merge", "+repage", "-gravity", "center", "-extent", "512x512", "-strip",
                    f"PNG32:{ROOT / '.github/assets/app-icon-512.png'}"], check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--import", dest="export", type=Path,
                        help="a Figma export of the alternates, to render too")
    args = parser.parse_args()
    if not ICTOOL.exists():
        sys.exit(f"Icon Composer's ictool not found at {ICTOOL}")

    (BASE / "Assets/envelope.svg").write_text(envelope_svg())
    (BASE / "icon.json").write_text(json.dumps(default_document(), indent=2) + "\n")

    render(BASE, OUT / "nimbra-light.png", SIZE, BODY)
    render(BASE, OUT / "nimbra-dark.png", SIZE, BODY, "Dark")
    with tempfile.TemporaryDirectory() as scratch:
        scratch = Path(scratch)
        for key in THEMES if args.export else []:
            doc = scratch / f"{key}.icon"
            alternate_document(doc, args.export / f"{key}.png")
            render(doc, OUT / f"{key}.png", SIZE, BODY)
            print(f"{key}: {OUT / f'{key}.png'}")
        render_extras(scratch)


if __name__ == "__main__":
    main()
