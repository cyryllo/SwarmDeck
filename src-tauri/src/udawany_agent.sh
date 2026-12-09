# Udawany agent do testów SwarmDecka (bez prawdziwego modelu). Naśladuje ekran agenta konsolowego:
# praca = linia z „esc to interrupt”, pytanie o zgodę = „Do you want to proceed?” (znika po odpowiedzi),
# koniec = cisza + monit „> ”.
# Użycie: bash -c "$SKRYPT" udawany-agent [zadanie] [scenariusz: praca|pytanie|gotowe] [sekundy pracy]

# teksty w języku interfejsu SwarmDecka (UDAWANY_JEZYK=en - zrzuty do instrukcji po angielsku)
if [ "$UDAWANY_JEZYK" = en ]; then
  T_PRACUJE='Working...'; T_CHCE='I want to run: npm test'; T_ODP='answer'; T_CZYTAM='Reading the project files'
  T_GOTOWE='Done.'; T_NAGLOWEK='Fake agent'; T_OPIS='(SwarmDeck test, no model)'
else
  T_PRACUJE='Pracuję...'; T_CHCE='Chcę uruchomić: npm test'; T_ODP='odpowiedź'; T_CZYTAM='Czytam pliki projektu'
  T_GOTOWE='Gotowe.'; T_NAGLOWEK='Udawany agent'; T_OPIS='(test SwarmDecka, bez modelu)'
fi

praca() { # $1 = sekundy
  local i=0 s='|/-\' n=$(( $1 * 10 ))
  while [ "$i" -lt "$n" ]; do
    printf '\r\e[36m%s\e[0m %s (%ds · esc to interrupt)\e[K' "${s:i%4:1}" "$T_PRACUJE" $(( i / 10 ))
    sleep 0.1; i=$(( i + 1 ))
  done
  printf '\r\e[K'
}

pytanie() {
  printf '\e[33m%s\e[0m\nDo you want to proceed?\n\e[33m❯\e[0m 1. Yes\n  2. No\n' "$T_CHCE"
  read -r odp
  # jak prawdziwi agenci: okienko pytania znika po odpowiedzi (5 wierszy z echem odpowiedzi)
  printf '\e[5A\e[J\e[90m✔ %s: %s\e[0m\n' "$T_ODP" "$odp"
}

# jak okno zaufania do folderu w Claude Code: menu bez numerów, strzałki + Enter, domyślnie „No, exit”
zaufanie() {
  local wybor=0 klawisz reszta
  while true; do
    printf '\e[1mDo you trust the files in this folder?\e[0m\n'
    if [ "$wybor" = 0 ]; then printf '\e[33m❯\e[0m No, exit\n  Yes, I trust this folder\n'; else printf '  No, exit\n\e[33m❯\e[0m Yes, I trust this folder\n'; fi
    printf '\e[90mEnter to confirm · Esc to cancel\e[0m\n'
    IFS= read -rsn1 klawisz
    if [ "$klawisz" = $'\e' ]; then
      read -rsn2 -t 0.1 reszta || true
      case "$reszta" in '[B') wybor=1 ;; '[A') wybor=0 ;; *) exit 1 ;; esac
    elif [ -z "$klawisz" ]; then
      printf '\e[4A\e[J'
      [ "$wybor" = 1 ] && { printf '\e[32m✔ trusted\e[0m\n\n'; return; }
      exit 1
    fi
    printf '\e[4A\e[J'
  done
}

zadanie() { # $1 tekst, $2 scenariusz, $3 sekundy
  printf '\e[94m> %s\e[0m\n\n' "$1"
  printf '\e[90m● %s\e[0m\n' "$T_CZYTAM"
  case "$2" in
    pytanie) praca 2; pytanie; praca 2 ;;
    *) praca "${3:-3}" ;;
  esac
  printf '\e[32m● %s\e[0m\n\n' "$T_GOTOWE"
}

printf '\e[1m%s\e[0m \e[90m%s\e[0m\n\n' "$T_NAGLOWEK" "$T_OPIS"
[ "$2" = zaufanie ] && { zaufanie; set -- "$1" gotowe 1; }
[ -n "$1" ] && zadanie "$1" "${2:-gotowe}" "${3:-3}"
while true; do
  printf '> '
  read -r linia || exit 0
  [ -z "$linia" ] && continue
  zadanie "$linia" "${UDAWANY_SCENARIUSZ:-pytanie}" 3
done
