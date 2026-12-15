#!/usr/bin/env bash
# Składa stronę projektu (GitHub Pages) w build/strona: site/ (EN i pl/), zrzuty i ilustracje z docs/img, logo, czcionki
# i instrukcję z docs/GUIDE.md + docs/PRZEWODNIK.md (site/guide.py -> /guide/ i /pl/guide/).
# Podgląd: python3 -m http.server -d build/strona 8000
set -euo pipefail
cd "$(dirname "$0")/.."
OUT=build/strona
rm -rf "$OUT"
mkdir -p "$OUT/pl/guide" "$OUT/guide" "$OUT/img" "$OUT/fonts"
cp site/style.css "$OUT/"
# wersja na stronie z package.json (major.minor - na main bywa wersja jeszcze niewydana); wcześniej wpisana ręcznie
# i została na 0.5
WERSJA="$(sed -n 's/^  "version": "\([0-9]*\.[0-9]*\)\..*/\1/p' package.json)"
[ -n "$WERSJA" ] || { echo "brak wersji w package.json" >&2; exit 1; }
sed "s/@WERSJA@/$WERSJA/g" site/index.html > "$OUT/index.html"
sed "s/@WERSJA@/$WERSJA/g" site/pl/index.html > "$OUT/pl/index.html"
cp -r docs/img/pl docs/img/en docs/img/ilustracje "$OUT/img/"
cp src-tauri/icons/128x128@2x.png "$OUT/img/logo.png" # maskotka - ta sama ikona co w programie
cp src-tauri/icons/64x64.png "$OUT/img/favicon.png"
cp public/fonts/Inter-Regular.ttf public/fonts/Inter-SemiBold.ttf public/fonts/Inter-Bold.ttf \
   public/fonts/JetBrainsMono-Regular.ttf public/fonts/*LICENSE* "$OUT/fonts/"
python3 site/guide.py docs/GUIDE.md "$OUT/guide/index.html" en ../img/ ../
python3 site/guide.py docs/PRZEWODNIK.md "$OUT/pl/guide/index.html" pl ../../img/ ../../
touch "$OUT/.nojekyll" # GitHub Pages bez Jekylla - pliki takie, jak są
echo "$OUT"
