#!/usr/bin/env python3
"""Makes an Icon Composer icon from a picture, for a build of one's own (`NIMBRA_MAC_ICON`,
scripts/bundle-macos.sh): own-icon.py <picture> <out.icon>

The system gives an icon its shape, so the picture has to reach every corner. One that
already has the shape (as Settings › Appearance › App Icon keeps it) is trimmed, and its
see-through corners take the colour of the edge beside them. Needs Pillow and numpy.
"""
import json
import shutil
import sys
from pathlib import Path

import numpy as np
from PIL import Image

SIDE = 1024

source, out = Path(sys.argv[1]), Path(sys.argv[2])
picture = Image.open(source).convert("RGBA")
box = picture.getchannel("A").point(lambda a: 255 if a >= 128 else 0).getbbox()
if not box:
    sys.exit("error: that picture is empty")
picture = picture.crop(box)
side = min(picture.size)
left, top = (picture.width - side) // 2, (picture.height - side) // 2
picture = picture.crop((left, top, left + side, top + side))

pixels = np.array(picture)
for row in pixels:
    solid = np.flatnonzero(row[:, 3] >= 250)
    if solid.size:
        row[: solid[0]] = row[solid[0]]
        row[solid[-1] :] = row[solid[-1]]
rows = np.flatnonzero((pixels[:, :, 3] >= 250).all(axis=1))
if not rows.size:
    sys.exit("error: that picture has no solid background")
pixels[: rows[0]] = pixels[rows[0]]
pixels[rows[-1] :] = pixels[rows[-1]]
full = Image.fromarray(pixels).convert("RGB").resize((SIDE, SIDE), Image.LANCZOS)

shutil.rmtree(out, ignore_errors=True)
(out / "Assets").mkdir(parents=True)
full.save(out / "Assets" / "picture.png")
layer = {"name": "picture", "image-name": "picture.png", "glass": False}
group = {
    "name": "Picture",
    "layers": [layer],
    "shadow": {"kind": "none", "opacity": 0.5},
    "translucency": {"enabled": False, "value": 0.5},
}
icon = {"groups": [group], "supported-platforms": {"squares": "shared"}}
(out / "icon.json").write_text(json.dumps(icon, indent=2) + "\n")
