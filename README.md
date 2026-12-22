<p align="center"><img src="docs/img/ilustracje/logo.png" alt="SwarmDeck - the mascot: a bee in glasses and a headset with a laptop" width="360"></p>

# SwarmDeck

![SwarmDeck - an apiary of AI agents: a beekeeper with the control panel among hives that are servers with Claude, Gemini and Ollama agents](docs/img/ilustracje/pasieka.jpg)

Work with many AI coding agents at once, without mixing up the windows. SwarmDeck puts every agent session -
Claude Code, OpenAI Codex CLI, Gemini CLI, a local model on Ollama, an SSH session - in a panel with its own
color and shows at a glance which one is **working**, **waiting** for you, **done** or **idle**.

*(Polska wersja: [README_PL.md](README_PL.md))*

![SwarmDeck - panels](docs/img/en/panele.png)

## Features

- **A color and a state for every session**, also in the background; `Ctrl+Tab` jumps to the next waiting one.
- **Panels that never change on their own** - 1-4 columns, 2×2, 1+2, resizable, pinnable; sets as tabs and
  set templates (also the whole workspace at once).
- **Window panel** - a conversation instead of a terminal (ACP): steps as cards, diffs, a formatted plan to approve,
  Allow / Deny buttons, conversation history; also for local models. Long conversations open right away, and an unsent
  message waits with its session.
- **Three views at hand**: the **Dashboard** (every session, **Allow / Deny** right from the tile, your Claude and
  Codex plan limits), **Session** (one full screen, the rest in a list on the left) and **Panels**; plus desktop
  notifications and a tray icon.
- **Any agent** - install and update agents from the app, without a terminal or sudo.
- **Local models** (Ollama, LiteLLM) with a built-in chat - in a window or a terminal - that can use files, a sandboxed
  terminal and the web.
- **Quick switch** (`Ctrl+Shift+K`) - jump to any session, set, file or action by typing part of its name.
- **SSH sessions** from a saved list in groups, plus **RDP / VNC** opened in the system remote desktop program;
  import from Remote Desktop Manager (CSV) - passwords are never stored.
- **Knowledge base** (Linux) - `CLAUDE.md`, notes, TODO and Claude memory in one folder (Nextcloud, NAS), linked into
  your projects: the same knowledge on every computer.
- **Files and preview** - who changed which file, a code editor, diffs, a shell under every agent.
- Settings backup (export / import) and Polish or English; Linux (also ARM64), Windows and macOS (Apple Silicon, experimental).

## Install

**Debian, Ubuntu and derivatives** (APT repository - updates come with your system updates):

```bash
curl -fsSLo /tmp/cyryllo-archive-keyring.deb https://deb.cyryllo.pl/cyryllo-archive-keyring.deb
sudo apt install /tmp/cyryllo-archive-keyring.deb
sudo apt update && sudo apt install swarmdeck
```

**Linux on ARM** (64-bit - Raspberry Pi 4/5, ARM servers and laptops): the `swarmdeck_…_arm64.deb` from the
[Releases](../../releases) page - `sudo apt install ./swarmdeck_*_arm64.deb` (the APT repository is amd64 only).

**Windows**: the installer (`.exe`) from the [Releases](../../releases) page. The `.deb` is there too.

**macOS** (Apple Silicon - M1 and newer; experimental, Intel Macs are not supported): the `.dmg` from the
[Releases](../../releases) page - drag SwarmDeck to Applications. The app isn't signed with an Apple Developer
certificate, so macOS blocks the first start: open System Settings → Privacy & Security → "Open Anyway", or run
once in Terminal:

```bash
xattr -dr com.apple.quarantine /Applications/SwarmDeck.app
```

The `.dmg` is built separately, so it may come later than the rest of a release or be missing from some versions.

## What's new

The main changes in 0.9:

- **0.9.14** - an unsent message stays with its session, long file changes are shortened to 60 lines.
- **0.9.13** - fast switching between sets with long conversations.
- **0.9.12** - the **Session** button in the top bar, the bee in the tray.
- **0.9.11** - a `.deb` for Linux on ARM (64-bit).
- **0.9.10** - dragging tabs and panels works on Windows.
- **0.9.9** - a formatted plan to approve, "done" in a shell or SSH only when the prompt comes back, `exit` closes
  the session, file preview fixes on Windows.
- **0.9.8** - a new icon and the first `.dmg` for macOS (Apple Silicon).
- **0.9.1-0.9.3** - connections in groups, RDP / VNC, import from Remote Desktop Manager, the **Connections** button.

The full list: [Releases](../../releases).

## Documentation

- [User guide](docs/GUIDE.md) - every screen with a screenshot ([po polsku](docs/PRZEWODNIK.md))
- [Development](docs/DEVELOPMENT.md) - building from source, tests, how state detection works
- [Bug reports and ideas](../../issues)

## Support this project

![SwarmDeck - AI swarm management: a beekeeper conducting a swarm of agents, hives for Claude, Gemini, OpenCode and local models](docs/img/ilustracje/dyrygent.jpg)

This software is free and open source, and it will stay that way. If you find it useful, you can buy me a
coffee. Donations help cover servers, domains and test hardware.

[![Buy me a coffee](https://img.shields.io/badge/Buy_me_a_coffee-buycoffee.to-F2A33A?style=for-the-badge)](https://buycoffee.to/cyryllo)

Link: https://buycoffee.to/cyryllo

Note: buycoffee.to is a Polish service. Payments by card, Google Pay and Apple Pay are available.

## License

[GPL-3.0](LICENSE). SwarmDeck is an independent project, not affiliated with Anthropic, OpenAI, Google, Ollama
or LiteLLM.
