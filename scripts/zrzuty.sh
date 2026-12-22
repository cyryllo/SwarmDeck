#!/usr/bin/env bash
# Zrzuty ekranu do instrukcji i strony: każdy ekran po polsku i po angielsku (docs/img/<język>/<nazwa>.png).
# Tryb pokazowy (udawani agenci, bez prawdziwego modelu) w wirtualnym ekranie - pulpit użytkownika nietknięty,
# powiadomień tryb pokazowy nie wysyła. Wymaga: xvfb-run, ImageMagick (import), zbudowanego programu:
#   npx tauri build --debug --no-bundle && scripts/zrzuty.sh [nazwa...]
set -euo pipefail
cd "$(dirname "$0")/.."
PROGRAM="$PWD/src-tauri/target/debug/swarmdeck"
[ -x "$PROGRAM" ] || { echo "brak $PROGRAM - najpierw: npx tauri build --debug --no-bundle" >&2; exit 1; }

# nazwa zrzutu = widok pokazowy (SWARMDECK_DEMO_WIDOK, obsługa w src/App.svelte)
declare -A WIDOKI=(
  [panele]="panele-okna"
  [pulpit]="pulpit"
  [sesja]="sesja-pelna:src/lib/deck.svelte.ts"
  [nowa-sesja]="nowa"
  [nowa-ssh]="nowa-ssh"
  [panel-terminal]="panele-terminal"
  [szukaj]="szukaj:rabat"
  [szablon]="szablon-okno"
  [zapis-szablonu]="szablon-zapis"
  [lokalne]="lokalne"
  [agenci]="ustawienia:agenci"
  [ustawienia]="ustawienia:ogolne"
  [ustawienia-szablony]="ustawienia:szablony"
  [ustawienia-ssh]="ustawienia:ssh"
  [import-polaczen]="import-csv:scripts/przyklad-rdm.csv"
  [ustawienia-internet]="ustawienia:internet"
  [podglad]="podglad:README.md"
  [zakoncz]="zakoncz"
  [okno]="okno"
)
NAZWY=("$@")
[ ${#NAZWY[@]} -eq 0 ] && NAZWY=("${!WIDOKI[@]}")

zrzut() {
    local jezyk="$1" nazwa="$2" widok plik
    widok="${WIDOKI[$nazwa]}"
    # szukanie: słowo z danych pokazowych w danym języku
    [ "$nazwa" = szukaj ] && [ "$jezyk" = en ] && widok="szukaj:discount"
    plik="docs/img/$jezyk/$nazwa.png"
    SWARMDECK_DEMO=1 SWARMDECK_DEMO_JEZYK="$jezyk" SWARMDECK_DEMO_KATALOG="$PWD" SWARMDECK_DEMO_WIDOK="$widok" GDK_BACKEND=x11 \
      xvfb-run -a -s "-screen 0 1600x900x24" bash -c "\"$PROGRAM\" & sleep 12; import -window root \"$plik\"; kill %1" >/dev/null 2>&1
    echo "$plik"
}

# po kilka naraz (każdy zrzut to ~12 s czekania); start co 1 s, żeby xvfb-run nie wybrały tego samego ekranu
NARAZ="${NARAZ:-4}"
for jezyk in pl en; do
  mkdir -p "docs/img/$jezyk"
  for nazwa in "${NAZWY[@]}"; do
    while [ "$(jobs -rp | wc -l)" -ge "$NARAZ" ]; do wait -n || true; done
    zrzut "$jezyk" "$nazwa" &
    sleep 1
  done
done
wait
