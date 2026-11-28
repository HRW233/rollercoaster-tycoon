#!/usr/bin/env bash
# Regenerate every icon and sprite sheet from code.
#
# The heavy lifting is the Rust generator in crates/tools/gen_art, which needs no
# system graphics libraries. If you only want to re-rasterise the SVG mark with
# external tools, the equivalent commands are listed at the bottom.
set -euo pipefail

cd "$(dirname "$0")/.."

echo "==> generating sprites, icons and the social card"
cargo run --quiet -p gen_art

echo "==> output"
find crates/game/assets/art crates/game/static -maxdepth 1 -type f -printf '  %p\n' 2>/dev/null \
  || ls -1 crates/game/assets/art crates/game/static

# Equivalent rasterisation with external tools, if you would rather not use the
# Rust generator (the checked-in PNGs are produced by the generator above):
#
#   resvg crates/game/static/icon.svg crates/game/static/icon-512.png -w 512 -h 512
#   for size in 32 180 192; do
#     resvg crates/game/static/icon.svg "crates/game/static/icon-$size.png" -w "$size" -h "$size"
#   done
#   npx sharp-cli -i crates/game/static/icon.svg -o crates/game/static/favicon.ico resize 48 48
