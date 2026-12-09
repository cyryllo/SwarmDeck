# SwarmDeck

Work with many AI coding agents at once, without mixing up the windows. SwarmDeck is a desktop app
that puts several agent sessions side by side in panels. Each panel is a real terminal running an agent:
Claude Code, OpenAI Codex CLI, any other console command, or a chat with your own model from
[Ollama](https://ollama.com) or a [LiteLLM](https://github.com/BerriAI/litellm) router. Every session has
its own color and shows its state at a glance: **working**, **waiting**, **done** or **idle**.
You can see which agent is waiting for your answer and jump straight to it.

*(Polska wersja tego pliku: [README_PL.md](README_PL.md))*

> **Status: 0.5.** The base works: panels and sets with real terminals, session colors,
> state detection, the dashboard, local models. More screens from the design are coming (see [Roadmap](#roadmap)).
> Linux first, Windows later. [Bug reports and feedback](../../issues) are welcome.

![SwarmDeck - panels](screenshots/swarmdeck-panele.png)

## What works now

- **Panels with real terminals** - layouts 1, 2, 3, 4 columns (for wide screens), 2x2 and 1+2.
  A session keeps running in the background when it leaves its panel.
- **A color for every session** - in the panel header, in the session list and everywhere else,
  so you always know which window is which.
- **State detection** - working / waiting / done / idle, also for sessions in the background.
  `Ctrl+Tab` jumps to the next waiting session.
- **Panels never change on their own.** A session from the list goes into the least recently used
  panel, and only when you click it. A pinned panel is never replaced.
- **Any agent** - Claude Code, OpenAI Codex CLI, Gemini CLI, Qwen Code, GitHub Copilot CLI,
  OpenCode, a plain shell or your own command.
- **Agents** (Settings → Agents) - install, update and uninstall agents without a terminal and without sudo
  (Claude Code with its own installer, npm agents into `~/.local`), with the latest versions
  and an update dot on the gear icon. Each agent has an editable profile: command, arguments, environment,
  state patterns, the keys for Allow / Deny.

  ![SwarmDeck - agents](screenshots/swarmdeck-agenci.png)
- **Claude Code hooks** - Claude Code reports by itself when you send a prompt, when it asks for permission,
  when it finishes and which files it changed - SwarmDeck passes the hooks only to its own sessions
  (`--settings`), your own Claude settings stay untouched.
- **Local models** - pick "Ollama" or "LiteLLM" as the agent, enter the address (IP:port) and, for LiteLLM,
  an optional key, then choose a model from the list. SwarmDeck has a built-in chat, so nothing has to
  be installed. If [LamaDeck](https://github.com/cyryllo/LamaDeck) is installed, its Ollama hosts and
  LiteLLM router are picked up automatically.
- **Tools for local models, with switches** (like in LamaDeck): **Files** (list, read, search; writing only with
  your approval), **Terminal** (every command needs your approval and runs in a bubblewrap sandbox - only the
  project folder is writable, the home folder is hidden, network only with Internet on) and **Internet** (web
  search through your SearXNG or an Ollama account - set in Settings; SwarmDeck installs nothing).
- **File tree and preview** - the project's files under the session list, dots in the colors of the sessions
  that changed a file (a warning when two sessions changed it); a preview floating over the panels: code
  editor, changes (git diff), Markdown with clickable checkboxes, web page, image.

  ![SwarmDeck - file preview](screenshots/swarmdeck-podglad.png)
- **SSH sessions** - pick "SSH (remote server)" as the agent and choose a saved connection (host or IP, port,
  user, optional key; Settings → SSH connections) or a host from your `~/.ssh/config`. After connecting:
  a plain shell, an agent on the server (e.g. Claude Code, with its own state detection) or your own command,
  optionally in a folder on the server. **Passwords are never saved** - when the server asks for one, you type
  it in the panel's terminal and the session shows as waiting.
- **New session** - pick the project folder (system folder dialog or one of the recent folders),
  the agent, a color and a set.
- **Set templates** - "+" next to the set tabs opens a whole set from a template in a project folder (layout,
  sessions, pins); right-click a tab to save it as a template; edit them in Settings → Templates.
- **Sets** - tabs above the panels (`Ctrl+1..9`), e.g. one per project, each with its own layout, panels
  and sessions. A dot on the tab shows that a session in that set is waiting.
- **Dashboard** (`Ctrl+Shift+D`) - tiles of all sessions from all sets: counters that filter, waiting ones
  first, the last task, the last lines of the screen, git branch, time in the current state and
  **Allow / Deny** right from the tile.

  ![SwarmDeck - dashboard](screenshots/swarmdeck-pulpit.png)
- **Restart and search** - a finished session restarts with one click (↻, Reconnect for SSH);
  Ctrl+Shift+F searches in the terminal, also in the scrollback.
- **Single session view** (from the dashboard or the □| icon in a panel header) - one session on the whole screen:
  the project's files on the left, a file preview as a column on the right (resizable), a bar of the other
  sessions and Allow / Deny when it is waiting.
- **A terminal at the bottom** - the terminal icon in a panel header (and in the single session view) opens a plain
  local shell in the project folder under the agent; drag its top edge to change the height.
- **Pinned panels stay on screen** - layouts with fewer panels than the pinned ones need are disabled.
- **Desktop notifications** when a session starts waiting or finishes (unless you are looking at it):
  what happened, what the agent asks about or the task, the set and the agent. On Linux a click opens the session.
- **Tray icon** with a dot when something is waiting; closing the window minimizes SwarmDeck to the tray
  so the agents keep working (can be turned off). Quitting while agents are working asks first.
- **Resizable panels** - drag the gaps between panels, double-click for equal sizes; remembered per set.
- **Sessions come back after a restart** - sets, layouts and sessions are remembered. Claude Code sessions
  resume their own conversation (each session gets its own conversation id).
- **Polish and English** - follows the system language; you can change it in Settings (the gear icon),
  where you also find "About" and "Support".

## Roadmap

- More testing on Windows.
- Claude Code on a local model (through Ollama or LiteLLM).

## Download

### Install from the APT repository (Debian, Ubuntu and derivatives)

    curl -fsSLo /tmp/cyryllo-archive-keyring.deb https://deb.cyryllo.pl/cyryllo-archive-keyring.deb
    sudo apt install /tmp/cyryllo-archive-keyring.deb
    sudo apt update && sudo apt install swarmdeck

Updates arrive with regular system updates. Other programs: https://deb.cyryllo.pl

### Packages

Packages are on the [Releases](../../releases) page: a `.deb` for Debian 12, Ubuntu 22.04 and newer, and an
installer for Windows (`.exe`, not tested much yet). Ollama and LiteLLM are not bundled - SwarmDeck connects
to them if you have them.

## How state detection works

Claude Code reports its state itself through hooks. For other agents SwarmDeck keeps a copy of every
session's screen (also in the background) and looks at its bottom lines a few times per second. Each agent
profile has patterns: for example, a permission question means **waiting**, "esc to interrupt" means
**working**. When an agent has no patterns, output after you press Enter means **working**, and silence after
work means **done**.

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
npx tauri dev                    # run with live reload
npx tauri build                  # release build and packages
cd src-tauri && cargo test       # tests (state detection, terminals, chat, model lists)
```

Translations: `src/lib/jezyki/en.json` (the Polish text is the key); `npm run tlumaczenia` checks that
every text has a translation.

`SWARMDECK_DEMO=1` starts a demo with fake agents in every state (no AI model needed).

Built with [Tauri 2](https://tauri.app), [xterm.js](https://xtermjs.org),
[portable-pty](https://crates.io/crates/portable-pty) and [Svelte 5](https://svelte.dev).

## Support this project

This software is free and open source, and it will stay that way. If you find it useful, you can buy me a coffee. Donations help cover servers, domains and test hardware.

[![Buy me a coffee](https://img.shields.io/badge/Buy_me_a_coffee-buycoffee.to-F2A33A?style=for-the-badge)](https://buycoffee.to/cyryllo)

Link: https://buycoffee.to/cyryllo

Note: buycoffee.to is a Polish service. Payments by card, Google Pay and Apple Pay are available.

## License

[GPL-3.0](LICENSE). SwarmDeck is an independent project, not affiliated with Anthropic, OpenAI, Ollama or LiteLLM.
