#!/bin/bash
# Makes the two fonts the Linux window is built with, linux/fonts/inter.ttf and
# linux/fonts/icons.ttf, from pinned releases of Inter and Lucide, and copies their licences
# beside them. Run it to change the characters or the icons, and commit the results.
#
#   ./scripts/linux-fonts.sh
#
# inter.ttf is Inter's variable font cut down to what the window writes: Latin letters,
# weights 400 to 700, at the size it's drawn for small text. icons.ttf holds only the icons
# the window shows, each at the code point given below, so `linux/src/look.rs` doesn't
# depend on Lucide's own numbering. Each font keeps its copyright and licence in its name
# table, which travels with it into the program.
#
# Needs curl, unzip, tar and python3 with fontTools (python3-fonttools).
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
out="$root/linux/fonts"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

inter_url=https://github.com/rsms/inter/releases/download/v4.1/Inter-4.1.zip
inter_sha256=9883fdd4a49d4fb66bd8177ba6625ef9a64aa45899767dde3d36aa425756b11e
lucide_url=https://registry.npmjs.org/lucide-static/-/lucide-static-1.94.0.tgz
lucide_sha256=87657154b89374c1d11842cfe2e86f128d5a0991ef28324e6442d8b1ec8fe124

# The icons, in the order of their code points from U+E000. Add to the end, and give the
# new one a name in linux/src/look.rs.
icons=(
  audio-waveform zap palette arrow-right-left unfold-horizontal waves star wind
  move-horizontal rainbow fold-horizontal layers cloud-rain power rotate-cw turtle rabbit
  sun-dim sun
)

fetch() { # <url> <sha256> <file>
  curl -fsSL -o "$3" "$1"
  echo "$2  $3" | sha256sum --check --quiet
}
fetch "$inter_url" "$inter_sha256" "$work/inter.zip"
fetch "$lucide_url" "$lucide_sha256" "$work/lucide.tgz"
mkdir "$work/inter" "$work/lucide"
unzip -q "$work/inter.zip" InterVariable.ttf LICENSE.txt -d "$work/inter"
tar -xzf "$work/lucide.tgz" -C "$work/lucide" package/font/lucide.ttf package/font/codepoints.json package/LICENSE

mkdir -p "$out"
cp "$work/inter/LICENSE.txt" "$out/inter-LICENSE.txt"
cp "$work/lucide/package/LICENSE" "$out/icons-LICENSE.txt"

# A fixed date in the fonts, so the same sources give the same bytes.
SOURCE_DATE_EPOCH=1700000000 python3 -I - "$work" "$out" "${icons[@]}" <<'PYTHON'
import json, sys
from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

work, out, icons = sys.argv[1], sys.argv[2], sys.argv[3:]

def cut(font, unicodes, name_ids):
    options = subset.Options()
    options.layout_features = []   # the window places letters one by one: no kerning, no ligatures
    options.name_IDs = name_ids
    options.notdef_outline = True
    options.glyph_names = False
    subsetter = subset.Subsetter(options)
    subsetter.populate(unicodes=unicodes)
    subsetter.subset(font)

inter = TTFont(f"{work}/inter/InterVariable.ttf")
# Small text's shapes, and the weights from regular to bold.
inter = instancer.instantiateVariableFont(inter, {"opsz": 14, "wght": (400, 700)})
# Written out and read back: cut straight after, fontTools finds glyphs missing from the
# table of variations.
inter.save(f"{work}/inter-instance.ttf")
inter = TTFont(f"{work}/inter-instance.ttf")
letters = list(range(0x20, 0x7F)) + list(range(0xA0, 0x100))
letters += [0x2013, 0x2014, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2026, 0x2190, 0x2192]
# 0 is the copyright line, 13 and 14 the licence and where to read it.
cut(inter, letters, [0, 1, 2, 3, 4, 5, 6, 13, 14])
inter.save(f"{out}/inter.ttf")

lucide = TTFont(f"{work}/lucide/package/font/lucide.ttf")
# Its ligatures (an icon for its name typed out) aren't used here, and fontTools can't read
# the table they're in.
del lucide["GSUB"]
theirs = json.load(open(f"{work}/lucide/package/font/codepoints.json"))
glyphs = lucide.getBestCmap()
ours = {0xE000 + index: glyphs[theirs[name]] for index, name in enumerate(icons)}
for table in lucide["cmap"].tables:
    table.cmap = dict(ours)
cut(lucide, list(ours), [1, 2, 3, 4, 5, 6])
licence = open(f"{work}/lucide/package/LICENSE").read()
names = lucide["name"]
names.setName(licence.split("\n\n")[1].strip(), 0, 3, 1, 0x409)
names.setName(licence, 13, 3, 1, 0x409)
names.setName("https://lucide.dev/license", 14, 3, 1, 0x409)
lucide.save(f"{out}/icons.ttf")
PYTHON

ls -l "$out"
