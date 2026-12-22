# SwarmDeck - rozwój programu

(In English: [DEVELOPMENT.md](DEVELOPMENT.md))

## Budowanie ze źródeł

Wymagania: [Rust](https://rustup.rs) (stable), Node.js 20+ i
[wymagania Tauri](https://v2.tauri.app/start/prerequisites/). Na Debianie/Ubuntu:

```bash
sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev \
  libayatana-appindicator3-dev librsvg2-dev
```

Potem:

```bash
npm install
node scripts/czat-sidecar.mjs    # buduje swarmdeck-czat (czat dla lokalnych modeli), potrzebny Tauri
npx tauri dev                    # uruchomienie z podglądem zmian na żywo
npx tauri build                  # wersja wydana i paczki
```

## Testy i sprawdzenia

```bash
cd src-tauri && cargo test --workspace   # rozpoznawanie stanu, prawdziwy PTY z udawanym agentem, czat, listy modeli, SSH
npm run check                            # typy Svelte / TypeScript
npm run tlumaczenia                      # każdy tekst interfejsu ma tłumaczenie angielskie
```

Testy na żywo, po jednym: `cargo test claude_na_zywo -- --ignored` uruchamia prawdziwy Claude Code (zużywa
Twoje konto); `cargo test ssh_na_zywo -- --ignored` łączy się z `localhost` i sprawdza tylko, czy pytanie
o hasło daje stan „czeka”.

## Tłumaczenia

Każdy tekst interfejsu idzie przez `t("tekst po polsku")`; tekst polski jest kluczem, a tłumaczenie angielskie
jest w `src/lib/jezyki/en.json`. Komunikaty backendu: `tr(pl, en)` (`src-tauri/src/jezyk.rs`).

## Tryb pokazowy i zrzuty

`SWARMDECK_DEMO=1` uruchamia pokaz z udawanymi agentami we wszystkich stanach - bez modelu AI, bez zapisywania
i bez powiadomień na pulpicie. `SWARMDECK_DEMO_WIDOK` otwiera wybrany ekran (patrz `src/App.svelte`),
`SWARMDECK_DEMO_JEZYK=pl|en` ustawia język.

`scripts/zrzuty.sh` robi wszystkie zrzuty instrukcji w obu językach (`docs/img/<język>/`) w wirtualnym ekranie
(`xvfb-run`, ImageMagick).

`SWARMDECK_POMIAR=/ścieżka/plik.log` (także poza pokazem) mierzy każde przełączenie zestawu: czas, terminale ze zmianą
rozmiaru, narysowane elementy rozmów - na dolnym pasku i w pliku. Widok pokazowy `pomiar-zestawow[:N][:tlo|:stan]` robi to
na długich udawanych rozmowach.

## Wydania

Tag `vX.Y.Z` uruchamia `.github/workflows/release.yml`: testy, `.deb` (amd64 i arm64), instalator Windows i wydanie z opisem
z `packaging/release-notes/X.Y.Z.md`. Obraz `.dmg` dla macOS powstaje tylko przy ręcznym uruchomieniu workflow (na gałęzi, nie
na tagu) i jest dokładany do wydania osobno.

## Strona projektu

`scripts/strona.sh` składa stronę w `build/strona`: `site/` (strona główna po angielsku, `pl/` po polsku),
zrzuty i instrukcję zamienioną na `/guide/` i `/pl/guide/` przez `site/guide.py` (bez zależności).
Podgląd: `python3 -m http.server -d build/strona 8000`.

## Jak działa rozpoznawanie stanu

Claude Code sam zgłasza swój stan przez hooki: SwarmDeck dokłada `--settings` z hookami tylko swoim sesjom,
a każde zdarzenie trafia do pliku, który SwarmDeck czyta.

Dla pozostałych agentów SwarmDeck trzyma kopię ekranu każdej sesji (vt100, także w tle) i co 200 ms sprawdza
jego dolne wiersze. Każdy profil agenta ma wzorce: pytanie o zgodę oznacza **czeka**, „esc to interrupt”
oznacza **pracuje**. Bez wzorców ruch na ekranie po Enterze oznacza **pracuje**, a cisza po pracy - **gotowe**
(do czasu, aż spojrzysz na sesję - wtedy **bezczynna**). Wzorce są w profilach agentów
(`src-tauri/src/profil.rs`, edycja w Ustawienia → Agenci), nie w logice programu.

## Układ kodu

- `src/` - interfejs (Svelte 5 + TypeScript): `App.svelte`, `lib/deck.svelte.ts` (sesje, zestawy, panele),
  `lib/terminale.ts` (terminale xterm.js żyjące niezależnie od paneli).
- `src-tauri/src/` - backend (Rust, Tauri 2): `terminal.rs` (PTY przez portable-pty, ConPTY na Windowsie),
  `stan.rs` (rozpoznawanie stanu), `profil.rs` (profile agentów), `agenci.rs` (instalacja agentów), `ssh.rs`,
  `pliki.rs` (drzewo plików, git), `zrodla.rs` (Ollama / LiteLLM).
- `src-tauri/czat/` - `swarmdeck-czat`, konsolowy agent czatu dla lokalnych modeli (narzędzia, piaskownica
  bubblewrap, wyszukiwanie w sieci).

Zbudowane na [Tauri 2](https://tauri.app), [xterm.js](https://xtermjs.org),
[portable-pty](https://crates.io/crates/portable-pty) i [Svelte 5](https://svelte.dev).
