# Udawany agent do testów SwarmDecka (bez prawdziwego modelu). Naśladuje ekran agenta konsolowego:
# praca = linia z „esc to interrupt”, pytanie o zgodę = „Do you want to proceed?” (znika po odpowiedzi),
# koniec = cisza + monit „> ”.
# Użycie: bash -c "$SKRYPT" udawany-agent [zadanie] [scenariusz: praca|pytanie|gotowe] [sekundy pracy]

praca() { # $1 = sekundy
  local i=0 s='|/-\' n=$(( $1 * 10 ))
  while [ "$i" -lt "$n" ]; do
    printf '\r\e[36m%s\e[0m Pracuję... (%ds · esc to interrupt)\e[K' "${s:i%4:1}" $(( i / 10 ))
    sleep 0.1; i=$(( i + 1 ))
  done
  printf '\r\e[K'
}

pytanie() {
  printf '\e[33mChcę uruchomić: npm test\e[0m\nDo you want to proceed?\n\e[33m❯\e[0m 1. Yes\n  2. No\n'
  read -r odp
  # jak prawdziwi agenci: okienko pytania znika po odpowiedzi (5 wierszy z echem odpowiedzi)
  printf '\e[5A\e[J\e[90m✔ odpowiedź: %s\e[0m\n' "$odp"
}

zadanie() { # $1 tekst, $2 scenariusz, $3 sekundy
  printf '\e[94m> %s\e[0m\n\n' "$1"
  printf '\e[90m● Czytam pliki projektu\e[0m\n'
  case "$2" in
    pytanie) praca 2; pytanie; praca 2 ;;
    *) praca "${3:-3}" ;;
  esac
  printf '\e[32m● Gotowe.\e[0m\n\n'
}

printf '\e[1mUdawany agent\e[0m \e[90m(test SwarmDecka, bez modelu)\e[0m\n\n'
[ -n "$1" ] && zadanie "$1" "${2:-gotowe}" "${3:-3}"
while true; do
  printf '> '
  read -r linia || exit 0
  [ -z "$linia" ] && continue
  zadanie "$linia" "${UDAWANY_SCENARIUSZ:-pytanie}" 3
done
