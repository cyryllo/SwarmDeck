#!/usr/bin/env bash
# Składa stronę projektu (GitHub Pages) w build/strona: site/ (EN i pl/), zrzuty z docs/img, logo, czcionki
# i instrukcję z docs/GUIDE.md + docs/PRZEWODNIK.md (site/guide.py -> /guide/ i /pl/guide/).
# Podgląd: python3 -m http.server -d build/strona 8000
set -euo pipefail
cd "$(dirname "$0")/.."
OUT=build/strona
rm -rf "$OUT"
mkdir -p "$OUT/pl/guide" "$OUT/guide" "$OUT/img" "$OUT/fonts"
cp site/index.html site/style.css "$OUT/"
cp site/pl/index.html "$OUT/pl/"
cp -r docs/img/pl docs/img/en "$OUT/img/"
cp packaging/ikona.svg "$OUT/img/logo.svg"
cp public/fonts/Inter-Regular.ttf public/fonts/Inter-SemiBold.ttf public/fonts/Inter-Bold.ttf \
   public/fonts/JetBrainsMono-Regular.ttf public/fonts/*LICENSE* "$OUT/fonts/"
python3 site/guide.py docs/GUIDE.md "$OUT/guide/index.html" en ../img/ ../
python3 site/guide.py docs/PRZEWODNIK.md "$OUT/pl/guide/index.html" pl ../../img/ ../../
touch "$OUT/.nojekyll" # GitHub Pages bez Jekylla - pliki takie, jak są
echo "$OUT"
