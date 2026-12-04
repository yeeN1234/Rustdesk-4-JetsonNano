#!/usr/bin/env python3
"""Make CJK text visible in RustDesk's Flutter UI on Linux.

The Flutter engine shipped with RustDesk on Linux finds fonts by scanning
/usr/share/fonts itself (it does not use fontconfig) and has no per-character
fallback. Text is drawn with the families the UI asks for: Roboto, then
Ubuntu, Cantarell, DejaVu Sans, Liberation Sans, Arial. None of these has CJK
glyphs, so Chinese, Japanese and Korean text shows as boxes even when
Noto Sans CJK is installed.

This script copies the Traditional Chinese face of the installed Noto Sans CJK
collection under the family name "Cantarell", which is in that list and not
installed on JetPack's LXDE desktop. Latin text still comes from Ubuntu.

Usage: make-cjk-font.py <output-dir>   (needs fontTools: pip3 install fonttools)
Then install the two .otf files with install-cjk-font.sh.
"""
import sys
from pathlib import Path
from fontTools.ttLib import TTCollection

SRC = Path("/usr/share/fonts/opentype/noto")
FAMILY = "Cantarell"
out = Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)
for weight in ("Regular", "Bold"):
    fonts = TTCollection(str(SRC / f"NotoSansCJK-{weight}.ttc")).fonts
    face = next(f for f in fonts if f["name"].getDebugName(1) == "Noto Sans CJK TC")
    name = face["name"]
    name.names = [r for r in name.names if r.nameID not in (1, 2, 3, 4, 6, 16, 17, 21, 22)]
    full = FAMILY if weight == "Regular" else f"{FAMILY} {weight}"
    for pid, eid, lid in ((3, 1, 0x409), (1, 0, 0)):
        name.setName(FAMILY, 1, pid, eid, lid)
        name.setName(weight, 2, pid, eid, lid)
        name.setName(f"{FAMILY} CJK Alias {weight}", 3, pid, eid, lid)
        name.setName(full, 4, pid, eid, lid)
        name.setName(f"{FAMILY}-{weight}", 6, pid, eid, lid)
    path = out / f"Cantarell-CJK-{weight}.otf"
    face.save(str(path))
    print(path)
