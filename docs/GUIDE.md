# SwarmDeck user guide

SwarmDeck lets you work with many AI agents at once: Claude Code, OpenAI Codex CLI, Gemini CLI, a model on
Ollama and more. Every session gets its own **color** and shows its **state** at a glance: working, waiting
for you, done or idle. No more mixing up windows or missing an agent that waits for your permission.

(Wersja polska: [PRZEWODNIK.md](PRZEWODNIK.md))

## Installing

### Debian, Ubuntu and derivatives (APT repository)

```bash
curl -fsSLo /tmp/cyryllo-archive-keyring.deb https://deb.cyryllo.pl/cyryllo-archive-keyring.deb
sudo apt install /tmp/cyryllo-archive-keyring.deb
sudo apt update && sudo apt install swarmdeck
```

New versions come with your regular system updates. You can also download the `.deb` (Debian 12, Ubuntu
22.04 and newer) from the [Releases](https://github.com/cyryllo/SwarmDeck/releases) page.

### Linux on ARM (64-bit)

For Raspberry Pi 4/5 (64-bit system), ARM servers and laptops: download `swarmdeck_…_arm64.deb` from
[Releases](https://github.com/cyryllo/SwarmDeck/releases) and install it with
`sudo apt install ./swarmdeck_*_arm64.deb`. The APT repository has amd64 packages only, so new versions don't
come with system updates - download the new `.deb` the same way. On a Raspberry Pi the terminals can be slower
than on a PC.

### Windows

Download `SwarmDeck_..._x64-setup.exe` from [Releases](https://github.com/cyryllo/SwarmDeck/releases) and run
it. A new version installs over the old one; your settings and sessions stay. SwarmDeck tells you when a new
version is out: an amber dot on the gear and a **Download** button in Settings → About.

### macOS (Apple Silicon, experimental)

Download `SwarmDeck_..._aarch64.dmg` from [Releases](https://github.com/cyryllo/SwarmDeck/releases) and drag
SwarmDeck to Applications (M1 and newer; Intel Macs are not supported). The app is not signed with an Apple
Developer certificate, so macOS blocks the first start: System Settings → Privacy & Security → **Open Anyway**,
or once in Terminal:

```bash
xattr -dr com.apple.quarantine /Applications/SwarmDeck.app
```

A new version: download the new `.dmg` and drag it over the old app (settings stay). The `.dmg` is built separately,
so it may come later than the rest of a release or be missing from some versions. SwarmDeck tells you
when one is out, as on Windows. Not on macOS yet: the knowledge base is untested, the chat with a local model
can't run commands (its sandbox, bubblewrap, is Linux only), and a click on a notification doesn't open the session.

### Agents

SwarmDeck does not include the agents - it runs the ones you have. The easiest way to install them is in the
app: Settings → **Agents** (see [Agents](#agents)).

## Your first session

Click **+ New session** (top right, or `Ctrl+Shift+N`).

![New session](img/en/nowa-sesja.png)

- **Agent** - who does the work. Installed agents are at the top of the list, the ones not installed below
  (greyed out).
- **Project folder** - where the agent works. Pick it with **Choose…** or click one of the recent folders.
- **Name** - leave it empty and the session is called e.g. "shop · Claude".
- **Set** - the tab above the panels the session goes to (see [Sets](#sets)).
- **Color** - how you recognize the session everywhere: the panel header, the list, the dashboard and the
  file tree.

Click **Start** - the session opens in a panel.

## Three views

The buttons at the top left switch the view:

- **Dashboard** - tiles of every session from every set ([more](#dashboard)),
- **Session** - one session full screen, the others in a list on the left ([more](#single-session-view)),
- **Panels** - several sessions side by side, in sets (below).

## Panels

![Panels](img/en/panele.png)

Every panel is a real terminal running an agent. The panel header shows:

- the **session color** (the bar on the left) and a **state dot**,
- the name, the git branch (or the folder), and for SSH sessions the server address,
- the **state**: **working** (blue), **waiting** (amber - the agent asks for permission or waits for an
  answer), **done** (green - it finished and you have not looked yet), **idle** (grey),
- buttons: **magnifier** (search), **terminal** (a shell at the bottom of the panel), **□|** (this session alone, full screen),
  **pin** (a pinned panel is never replaced), **✕** (end the session - click again to confirm).

**Right-click** a session (in the list, the panel header or a dashboard tile) for a menu: **Edit session…**
(name, color, set, and for a local model the model and access), open it alone full screen, and **Move left /
right**. You can also swap panels by dragging one header onto another.

Choose the **layout** at the top: 1, 2, 3, 4 columns, 2×2 or 1+2. Drag the gaps between panels to resize them
(double-click = equal). A set has as many panels as sessions (up
to 4): a new session grows the layout by itself, and layouts too small for the set's sessions are disabled.

**Panels never change on their own.** With more sessions than panels, the ones you can't see keep working in the background. Clicking a
session in the list on the left puts it into the least recently used panel (never a pinned one).

When a session ends (agent closed, SSH connection dropped), a **↻** appears in its header - it restarts the
session with the same settings. Claude Code resumes its conversation.

**A plain shell and SSH:** `exit` (or Ctrl+D) closes the session together with its panel. A dropped connection or an SSH
error stays on screen, so you can see what happened.

### Terminal at the bottom and search

The terminal icon in the header opens a **plain shell in the project folder** under the agent - for a quick
`git status` or `npm test`. Drag its top edge to change the height. **✕** hides it; the shell keeps running.

![Terminal in a panel](img/en/panel-terminal.png)

The **magnifier** in a panel header searches in its terminal, **Ctrl+Shift+F** in the terminal you typed in last (also in the scrollback): Enter - next,
Shift+Enter - previous, Esc closes.

![Search in the terminal](img/en/szukaj.png)

## Sets

The tabs above the panels are **sets** - e.g. one per project. Each has its own layout, panels and sessions.
`Ctrl+1…9` switches sets; a dot on a tab means a session in that set is waiting. Reorder the tabs by dragging them
or from their menu (right-click). Double-click a tab to
rename it; right-click for a menu (rename, save as template, close the set). A new set takes its name from the project of its first
session until you name it yourself.

**✕** on a tab closes the set. An empty one goes away at once; for a set with sessions SwarmDeck first lists them with
their states and asks - after you confirm, it ends their agents too.

### Set templates

A template is a ready-made set of sessions, e.g. "Claude + Codex + terminal in three columns". Click **+**
next to the tabs and pick a template - you only choose the project folder and the whole set opens: layout,
sessions in their places, pins.

![New set from a template](img/en/szablon.png)

The easiest way to make your own: arrange a set the way you like, then right-click its tab → **Save as
template…**.

![Saving a set as a template](img/en/zapis-szablonu.png)

**The whole workspace at once:** right-click any tab → **Save all as a template…** saves every tab together
with the project folders. Open such a template with **+** without picking a folder - all tabs come back
exactly as they were (sessions whose folder no longer exists are skipped).

Edit templates in Settings → **Templates** (name, layout, sessions: agent, color, pinned).

![Settings - templates](img/en/ustawienia-szablony.png)

## Dashboard

The **Dashboard** (`Ctrl+Shift+D`) shows every session from every set. Tiles arrange themselves: waiting
ones first (with an amber border), then working, done and idle. Each tile
shows the task, the last lines of the screen, the git branch and how long the session has been in its state.
The state counters at the top filter the tiles. When an agent asks for permission, answer **Allow / Deny**
right from the tile.

![Dashboard](img/en/pulpit.png)

At the top of the dashboard, next to the counters, a small **Claude** tile shows the use of the Pro / Max plan's
5-hour and weekly limits (amber from 80%); when they reset is in its tooltip. The data comes from the Claude Code status line after each Claude reply
in any session. Your own Claude Code status line keeps working - SwarmDeck runs it.
A similar **Codex** tile shows the limits of your ChatGPT plan (data from Codex sessions in a window). A tile is shown
only while you have a session of that agent open.

`Ctrl+Tab` jumps to the next waiting session - from any view.

## Single session view

The **Session** button in the top bar shows one session full screen: the one you last viewed this way, or the active one
if there is none. To open a particular session use **□|** (Go to session) on a dashboard tile or in a panel header.

- on the left, at the top - **all sessions**, set by set, each with its state; the open one is highlighted and
  stays in its place (the order doesn't change), a waiting one has an amber background; a click jumps to it,
- below them - the **project files**,
- on the right - the **file preview** as a column next to the terminal (drag its left edge to change the
  width),
- **Panels** at the top goes back to this session's set,
- at the bottom - an **Allow / Deny** bar when the session is waiting.

![Single session](img/en/sesja.png)

## Window panel

Instead of a terminal a session can be a **conversation in a window**. In **New session** pick View: **Window**.
It works with agents that speak ACP (Agent Client Protocol): Claude Code, Codex, Gemini CLI and the Ollama / LiteLLM chat.

- Your message is a blue bubble on the right. **@** attaches a project file, **/** suggests the agent's commands.
  Enter sends, Shift+Enter adds a line.
- The agent's steps (reading, searching, running, changing) are cards; click one for its output. File changes show
  right away as a diff (long ones - the first 60 lines, the rest after **Show … more lines**), **Preview** opens the file.
- **A plan to approve** (Claude Code's plan mode) is expanded and formatted right away: headings, lists, code.
- A permission request is an amber card: **Allow**, **Always in this session** or **Deny** - the same buttons are on
  the dashboard.
- The agent's questions (e.g. Claude's, before it starts) appear **one by one** in an amber box above the message
  field: answers as buttons (digits pick too), "Other answer", Back / Next / Send, Skip.
- **An unsent message** with its attachments stays with its session - go elsewhere and come back (until you close the
  program).
- **A long conversation** shows its end first, which keeps switching fast. Older messages come in as you scroll up, or with
  **Show earlier** at the very top.
- After the conversation is shortened (`/compact` or on its own) there is a **Conversation compacted** card; click it for
  the summary.
- Paste a screenshot with **Ctrl+V**, add an image file with **+ image**.
- At the bottom: **Model**, **Thinking**, **Mode** (when the agent asks for permission), the rest of the agent's
  settings under "⋯"; on the right **how much context is left** (tokens and estimated cost in the tooltip); **Stop**
  (or Esc).
- A code block in an answer has a **Copy** button; copy the whole answer (Markdown) with the icon that appears on
  hover.
- **History** (at the bottom, when the agent supports it - Claude Code, the Ollama / LiteLLM chat): earlier
  conversations in this project with title and date - click one to load it in the same panel, **+ New conversation**
  starts from scratch.
- A file path in a step card or in an answer is a link - click it to open the file in the preview; when the agent gave
  a line (or the text says `file.rs:42`) it opens in the Code view at that line.
- Hover your own message for **Copy** and **Send again** (e.g. after an error or a stop).
- The agent's notices (e.g. "Approaching your usage limit") are separate cards in the conversation. When the agent is
  not signed in, a bar with **Sign in** appears above the message field - it opens the terminal under the panel with
  the sign-in command (e.g. `claude /login`); the account is in the tooltip on the agent name in the header.
- A session without a name you typed takes its name from the conversation title the agent gives ("project · title").
- The **magnifier** searches the whole conversation, also the part not shown yet. Right-click a session → **Same conversation in a terminal** moves
  the conversation into a normal terminal - and back into the window.

A new session starts in a window by default (if the agent has the window add-on); pick a terminal under "View".
You can change the view later too - in **Edit session…** (right-click) and for each template session in
Settings → **Templates**.

Claude Code and Codex need an **add-on** for the window - install it in Settings → Agents ("Claude Code (ACP)",
"Codex (ACP)"). The Claude add-on uses your installed Claude Code and its sign-in.

![Window panel](img/en/okno.png)

## Files and preview

Under the session list is the **file tree** of the active session's project. A dot in a session's color means
that session changed the file; an amber exclamation mark means two sessions changed it (worth checking before
one overwrites the other's work). Right-click: open in the preview or the default app, show in the file
manager, copy the path, rename, move to trash.

Clicking a file path on an agent's screen (e.g. a link in a Claude Code answer) also opens it in SwarmDeck's
preview - code in the editor, images in the Image view.

Click a file to open the **preview**: **Code** (an editor with line numbers, `Ctrl+S` saves), **Changes**
(since the last commit), **Page** (HTML), **Image**, **Markdown** (with clickable checkboxes). In the panels
the preview floats over the terminals (Esc closes); the pin docks it as a column.

![File preview](img/en/podglad.png)

## Knowledge base (Linux)

Files that usually stay out of git but help agents work - `CLAUDE.md`, `NOTATKI.md`, `TODO.md`, `AGENTS.md`,
`GEMINI.md`, Claude memory - can live in **one folder for all projects**. The project keeps links (symlinks), so agents
see ordinary files. Put that folder in Nextcloud or on a NAS and the same knowledge is on every computer.

![Knowledge base](img/en/ustawienia-wiedza.png)

- **Settings → Knowledge base**: choose where the base is. A **synced folder** (Nextcloud, Syncthing - the client's
  local folder) or a **NAS share** (mounted SMB / NFS). With a NAS, SwarmDeck keeps a local copy and syncs it itself (at
  start, every 5 minutes and after an agent's turn), so agents have their knowledge even without the NAS.
- **Connecting a project**: right-click a session → **Connect to knowledge base…**. The window shows what will happen
  to every file before anything is moved; files tracked by git stay in the repository, and the links are added to
  `.gitignore`. Projects are recognised by their repository address (`origin`), not by their path.
- **Another computer**: clone the repository and open a session in it - SwarmDeck connects the files from the base by
  itself (a bar at the top, "Undo" disconnects). When a file on this computer differs from the base, it shows the
  differences and asks: **Take from the base**, **Keep local** or **Skip this file**. The rejected version goes to
  `.kosz/` in the base - nothing is lost.
- **A purple book** in the session header = the project's knowledge is in the base (tooltip: files and sync state,
  click opens the folder). Amber = the base has conflict copies (e.g. a Nextcloud "conflicted copy") - compare them and
  pick a version in Settings. In the file tree, files from the base are marked **⛓ base**.
- **Shared instructions**: the base's main folder has `WSPOLNE.md` - check Claude Code / Codex / Gemini and their
  global instructions (`~/.claude/CLAUDE.md` etc.) become a link to it. `INDEX.md` lists the projects (SwarmDeck keeps
  the part between the markers up to date, the rest is yours).
- **Disconnect from knowledge base** (session menu) turns the links back into regular files; the base stays unchanged.
- Keys, `.env` and `.claude/settings.local.json` never go to the base. The knowledge base is not available on Windows
  (links there would need Developer Mode).

## SSH sessions

In "New session" choose the **SSH (remote server)** agent, then a connection from the list saved in the app (hosts
from your `~/.ssh/config` show up once you turn that option on at the bottom of Settings → Connections). **+ Add** saves a new one: name, host or IP, port, user, optional key.

![New SSH session](img/en/nowa-ssh.png)

- **After connecting**: a plain shell, an agent on the server (e.g. Claude Code - with state detection) or
  your own command; optionally in a folder on the server.
- **State**: a long command (e.g. `apt upgrade`) is **done** only when the prompt comes back, and questions such as
  `[Y/n]` or the `sudo` password show as **waiting**. If SwarmDeck doesn't recognize your prompt, it takes the command as
  finished after a minute of silence on the screen. A plain shell works the same way.
- `exit` closes the session (see [Panels](#panels)).
- **SwarmDeck never saves passwords.** When the server asks for one, you type it in the terminal (e.g. from
  your password manager) - the session shows as **waiting** meanwhile. Logging in with a key or an SSH agent
  just works.
- Edit connections in Settings → **Connections**. You can sort them into **groups** (the "Group" field, a
  subgroup after `\`, e.g. `Linux servers\Test`) - the list and "New session" show them as collapsible branches.
- The same list holds **RDP and VNC** too. A remote desktop does not show in a panel - **Connect** opens it in
  the system program (KRDC, Remmina or FreeRDP; `mstsc` on Windows; on a Mac Windows App from the App Store for
  RDP and the built-in Screen Sharing for VNC). You also find them in **Ctrl+Shift+K**.
- **Connections** in the top bar (next to "Go to…") is the quickest way: a list with groups and search; a click
  on RDP / VNC opens the remote desktop program, a click on SSH opens a session in a panel right away (plain
  shell), and **⋯** next to SSH opens "New session" with that connection (agent on the server, folder).
- **Import from CSV…** reads an export from Remote Desktop Manager (Export → CSV): groups come over like
  folders, the import never carries passwords, and connections you already have are skipped. Before saving you
  see the group tree and choose what to import.

![Connections](img/en/ustawienia-ssh.png)

![Importing connections from CSV](img/en/import-polaczen.png)

## Local models (Ollama, LiteLLM)

You can choose **Ollama** or a **LiteLLM** router as the agent: enter the address (IP:port), an optional key
for LiteLLM, and pick a model from the list. SwarmDeck has a built-in chat - nothing to install apart from
Ollama / LiteLLM themselves, which SwarmDeck only connects to. If you have
[LamaDeck](https://github.com/cyryllo/LamaDeck), its servers are picked up automatically.

![Local model](img/en/lokalne.png)

The chat runs in a **window** (default) or in a terminal - pick "View" in "New session". In the window it looks like a
conversation with Claude Code: answers in Markdown, the model's "thinking" in grey, every tool as a step card (writing
and changing files with diffs), permission with **Allow / Always in this session / Deny** buttons, the model picker at
the bottom, `/nowa` for a new conversation. The conversation comes back after restarting SwarmDeck.

The model gets tools with **switches** (in "New session" and in the panel header):

- **Files** - list, read and search in the project folder; writing only with your approval,
- **Terminal** - every command needs your approval and runs in a sandbox (bubblewrap): only the project
  folder is writable, the home folder is hidden,
- **Internet** - web search and reading pages through your SearXNG or an Ollama account (Settings →
  **Internet**).

![Settings - internet](img/en/ustawienia-internet.png)

## Agents

Settings → **Agents**: console agents with their version, the latest version and **Install / Update /
Uninstall** buttons - no terminal, no admin rights (Claude Code with its own installer, the others with npm).
A dot on the gear = an agent has an update.

![Agents](img/en/agenci.png)

Click an agent to open its **profile**: command, arguments, environment variables, state patterns (how
SwarmDeck tells that the agent is working or waiting) and the keys for Allow / Deny. A **custom agent** is any
command with its own patterns.

Claude Code reports its state by itself (hooks) - SwarmDeck adds them only to its own sessions; your own Claude
settings stay untouched. The other agents are recognized from the screen.

## Notifications and tray

When a session starts waiting or finishes and you are not looking at it, you get a **notification**: what
happened, what it is about, the set and the agent. On Linux and Windows, clicking it brings the window to the front and opens that session full
screen.

Claude Code can go back to work by itself when something it ran in the background ends. Such turns notify only when the
agent wrote something to you, and at most once every 3 minutes.

The **tray icon** (the same bee as the app icon) gets an amber dot when something waits. Its menu shows how many sessions are waiting, working, done and
idle (colored circles as on the Dashboard) - clicking a state opens the Dashboard with only those sessions; **Show
SwarmDeck** brings the window to the front (on Windows the numbers are also in the tooltip on hover). Closing the window (✕) hides SwarmDeck in the tray - the
agents keep working (turn it off in Settings → General). Quit with **Quit** in the tray icon menu; if agents
are working, SwarmDeck asks first.

![Quit question](img/en/zakoncz.png)

## Settings

The gear at the top right. **General**: language (Polish / English), minimizing to the tray and the
**settings backup** - Export… / Import… keeps templates, connections, agents, Ollama / LiteLLM addresses and the
rest of the settings in one file. API keys go into the backup only with "Include API keys" checked; importing a
backup without keys keeps the keys you already have. Other
sections: Agents, Templates, Knowledge base, Connections, Internet, About, Support.

![Settings](img/en/ustawienia.png)

Sessions, sets and settings come back after a restart. Settings files: on Linux
`~/.config/pl.cyryllo.swarmdeck/`, on Windows `%APPDATA%\pl.cyryllo.swarmdeck\`,
on macOS `~/Library/Application Support/pl.cyryllo.swarmdeck/`.

## Keyboard shortcuts

| Shortcut | What it does |
|---|---|
| `Ctrl+Tab` | next waiting session |
| `Ctrl+1…9` | set 1…9 |
| `Ctrl+Shift+D` | Dashboard / Panels |
| `Ctrl+Shift+N` | new session |
| `Ctrl+Shift+F` | search in the terminal |
| `Ctrl+Shift+K` | go to… - type part of a session, set, file or action name (also the "Go to…" button at the top) |
| `Ctrl+S` | save the file in the preview |
| `Esc` | close the preview / search |

## When something doesn't work

- **The agent is installed but SwarmDeck doesn't see it.** Check that the agent's command works in a new
  terminal window (e.g. `claude --version`). SwarmDeck also looks in `~/.local/bin` and (on Windows) in the
  npm folder by itself.
- **The session state is wrong** (e.g. the agent works but shows "done"). The patterns for Gemini CLI, Qwen
  Code, Copilot CLI and OpenCode are preliminary - you can fix them in the agent's profile, and please
  [report](https://github.com/cyryllo/SwarmDeck/issues) what the agent shows on screen.
- **Blank or flickering terminals on Linux with an NVIDIA card** - start SwarmDeck with
  `WEBKIT_DISABLE_DMABUF_RENDERER=1`.
- **Switching between sets is slow** - start SwarmDeck with `SWARMDECK_POMIAR=/tmp/swarmdeck-pomiar.log`. After each
  switch the bottom bar and that file show the time and the number of drawn elements - attach it to your report (the file
  has the names of your sets, but no conversation content).
- **The warning `libayatana-appindicator is deprecated`** when started from a terminal is harmless - it is about the
  system library behind the tray icon.
- **Anything else** - [report it on GitHub](https://github.com/cyryllo/SwarmDeck/issues), ideally with a
  screenshot.
