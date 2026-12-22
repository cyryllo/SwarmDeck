# SwarmDeck - development

(Po polsku: [ROZWOJ.md](ROZWOJ.md))

## Building from source

Requirements: [Rust](https://rustup.rs) (stable), Node.js 20+ and the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/). On Debian/Ubuntu:

```bash
sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev \
  libayatana-appindicator3-dev librsvg2-dev
```

Then:

```bash
npm install
node scripts/czat-sidecar.mjs    # builds swarmdeck-czat (the chat for local models), needed by Tauri
npx tauri dev                    # run with live reload
npx tauri build                  # release build and packages
```

## Tests and checks

```bash
cd src-tauri && cargo test --workspace   # state detection, real PTY with a fake agent, chat, model lists, SSH
npm run check                            # Svelte / TypeScript types
npm run tlumaczenia                      # every interface text has an English translation
```

Live tests, run one at a time: `cargo test claude_na_zywo -- --ignored` runs the real Claude Code (uses your
account); `cargo test ssh_na_zywo -- --ignored` connects to `localhost` and only checks that the password
prompt shows as waiting.

## Translations

Every interface text goes through `t("Polish text")`; the Polish text is the key and the English translation is
in `src/lib/jezyki/en.json`. Backend messages use `tr(pl, en)` (`src-tauri/src/jezyk.rs`).

## Demo mode and screenshots

`SWARMDECK_DEMO=1` starts a demo with fake agents in every state - no AI model needed, nothing is saved and no
desktop notifications are sent. `SWARMDECK_DEMO_WIDOK` opens a given screen (see `src/App.svelte`),
`SWARMDECK_DEMO_JEZYK=pl|en` sets the language.

`scripts/zrzuty.sh` takes every screenshot of the guide in both languages (`docs/img/<lang>/`) in a virtual
screen (`xvfb-run`, ImageMagick).

`SWARMDECK_POMIAR=/path/file.log` (also outside the demo) measures every switch between sets: time, terminals that changed
size, drawn conversation elements - in the bottom bar and in the file. The demo view `pomiar-zestawow[:N][:tlo|:stan]` does it
on long fake conversations.

## Releases

A `vX.Y.Z` tag runs `.github/workflows/release.yml`: tests, `.deb` (amd64 and arm64), the Windows installer and a release with
notes from `packaging/release-notes/X.Y.Z.md`. The macOS `.dmg` is built only when the workflow is started by hand (on a branch,
not a tag) and is added to the release separately.

## Project site

`scripts/strona.sh` builds the site in `build/strona`: `site/` (English home page, `pl/` Polish), the
screenshots, and the user guide turned into `/guide/` and `/pl/guide/` by `site/guide.py` (no dependencies).
Preview: `python3 -m http.server -d build/strona 8000`.

## How state detection works

Claude Code reports its state itself through hooks: SwarmDeck passes `--settings` with hooks only to its own
sessions, and every event is appended to a file that SwarmDeck reads.

For other agents SwarmDeck keeps a copy of every session's screen (vt100, also in the background) and checks
its bottom lines every 200 ms. Each agent profile has patterns: a permission question means **waiting**,
"esc to interrupt" means **working**. Without patterns, output after you press Enter means **working**, and
silence after work means **done** (until you look at the session - then **idle**). The patterns live in the
agent profiles (`src-tauri/src/profil.rs`, editable in Settings → Agents), not in the program logic.

## Layout of the code

- `src/` - the interface (Svelte 5 + TypeScript): `App.svelte`, `lib/deck.svelte.ts` (sessions, sets, panels),
  `lib/terminale.ts` (xterm.js terminals living independently of the panels).
- `src-tauri/src/` - the backend (Rust, Tauri 2): `terminal.rs` (PTY via portable-pty, ConPTY on Windows),
  `stan.rs` (state detection), `profil.rs` (agent profiles), `agenci.rs` (installing agents), `ssh.rs`,
  `pliki.rs` (file tree, git), `zrodla.rs` (Ollama / LiteLLM).
- `src-tauri/czat/` - `swarmdeck-czat`, the console chat agent for local models (tools, bubblewrap sandbox,
  web search).

Built with [Tauri 2](https://tauri.app), [xterm.js](https://xtermjs.org),
[portable-pty](https://crates.io/crates/portable-pty) and [Svelte 5](https://svelte.dev).
