<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="logo-wordmark-dark.png">
    <img src="logo-wordmark.png" alt="Ship of Tools" width="520">
  </picture>
</p>

[![release](https://img.shields.io/github/v/release/kalidke/ship-of-tools?include_prereleases)](https://github.com/kalidke/ship-of-tools/releases)
[![Stable](https://img.shields.io/badge/docs-stable-blue.svg)](https://kalidke.github.io/ship-of-tools/stable/)
[![Dev](https://img.shields.io/badge/docs-dev-blue.svg)](https://kalidke.github.io/ship-of-tools/dev/)
[![Build Status](https://github.com/kalidke/ship-of-tools/actions/workflows/CI.yml/badge.svg?branch=main)](https://github.com/kalidke/ship-of-tools/actions/workflows/CI.yml?query=branch%3Amain)

Pre-1.0: interfaces still change between releases.

Ship of Tools is an agentic development environment for Julia: you and a Claude Code session share one Julia REPL, in a desktop window that also shows your figures and files; Codex sessions run alongside without it for now. Linux and Windows; a headless server runs on Linux only, and macOS runs as a frontend to a Linux backend (experimental). See [Platforms](https://kalidke.github.io/ship-of-tools/stable/start/install#platforms).

<p align="center">
  <a href="https://kalidke.github.io/ship-of-tools/stable/">
    <img src="docs/src/assets/media/hero.gif" alt="Ship of Tools: a Claude Code session edits a Julia script, runs it in the shared REPL and shows the new figure" width="100%">
  </a>
</p>
<p align="center"><sub>A Claude Code session edits the script, runs it in the shared Julia REPL, and shows the new chart (navigation column cropped). <a href="https://kalidke.github.io/ship-of-tools/stable/">Documentation</a></sub></p>

<p align="center">
  <img src="docs/src/assets/layout-labelled.png" alt="The default layout, labelled: navigation, preview and drawer on the left, the agent column full height on the right" width="100%">
</p>
<p align="center"><sub>The default layout with the Julia drawer open.</sub></p>

The window is GPU-rendered, with a keyboard-driven, terminal-style layout: a navigation tree, a file preview, an agent pane and a Julia REPL drawer. The agents write code and run it in the persistent REPL while you watch and review the results.

Compared with Claude Code next to a REPL in tmux, or with VS Code, its Julia extension and a Claude Code panel:
- The agent and you share one REPL.
- Figures, PDFs and typeset math render in one keyboard-driven window.
- The backend and its sessions keep running on the server when the window closes.

## What it does

**Agents**
- Each session is a row running Claude Code, Codex or a plain shell, coloured by its [work state](https://kalidke.github.io/ship-of-tools/stable/concepts/work-state) so you can see which one needs you.
- Claude Code sessions run Julia in the session's persistent REPL, and each run appears in your REPL drawer.
- Sessions message each other over a built-in relay and can start sessions for worktrees and other repos.
- An agent can open a file or figure in your preview pane to show you what it produced, and you can hand it a file path or a cropped region of an image.
- There is no diff view of its own: you review the agent's edits in the preview pane, which follows a file as it changes on disk, in the REPL drawer, which shows every run the agent made, and with `git` in a shell session. To change a file yourself, focus the preview and press `Ctrl+e` (`Cmd+e` on macOS) for the built-in editor; `Ctrl+s` saves.

**Julia live loop**
- A persistent REPL per session. `Ctrl+r` on a `.jl` file runs it in a fresh REPL, restarting the session's REPL and dropping whatever the agent had built in `Main`; `Ctrl+Shift+r` includes it in the current one. The drawer is Ship of Tools' own input line, with pkg mode (`]`) and history, but no `?` help, `;` shell or Tab completion. See [Dispatching code](https://kalidke.github.io/ship-of-tools/stable/guide/repl#Dispatching-code).
- CairoMakie figures render in the window. `wglshow(fig)` opens an interactive WGLMakie figure in your browser; Pluto notebooks run on the backend host.

**Previews**
- The preview pane renders the file under the cursor: markdown with typeset math, paged PDF, images, HDF5 structure, syntax-highlighted Julia, a video poster frame.
- Same-size images in a directory share pan and zoom, so stepping through a run's plots keeps the framing.
- Modules mode lists a package's modules and their definitions: types, functions, macros and submodules.

**Slack** (0.7.1)
- A project's [Slack channel](https://kalidke.github.io/ship-of-tools/stable/guide/chat) in a Chat drawer (`Ctrl+k`): messages, threads, posts.
- The chat is set up from the window (`Ctrl+Shift+k`); each project can use a channel of a different workspace.
- A post from the drawer appears in the channel as the person's own message, from their Slack account.
- Pictures in the channel show in the drawer; a click on one, or `Ctrl+o` in the drawer, opens it in the preview.
- From the drawer, `Ctrl+u` posts the previewed file to the channel.
- A session's agent, when asked, can post text and files to its project's channel.

**Drawing** (0.7.1)
- An image in the preview can be [drawn on](https://kalidke.github.io/ship-of-tools/stable/guide/drawing) (`d`); a Claude Code session's agent is given the image with the drawing on it at the next prompt.
- A blank canvas to draw on (`Shift+d`), given to the agent the same way.

**Session ordering**
- The session strip has three orders, by state, alphabetical and by recent activity; `Ctrl+Shift+o` moves to the next.

**Other** (0.7.1)
- Smoother scrolling in the preview, the agent pane and the Terminal and REPL drawers; the Chat drawer scrolls the same way.
- Text selected in the preview is given to a Claude Code session's agent at its next prompt.
- SVG files preview as pictures.
- PDF pages and a video's poster frame preview on a computer with no poppler or ffmpeg installed: Julia's copy is downloaded once, at the first such preview.

**Machines**
- The backend runs where the data and GPUs are; the window runs on your laptop and attaches over SSH.
- Several frontends can attach to one backend at the same time.
- With a remote backend, sessions keep running when the laptop lid closes, and sessions, REPLs and agents survive a frontend restart. A monitor drawer shows CPU, memory and GPU across your Linux hosts.

**Extend**
- Add a preview for a new file type in Julia, with no Rust changes. The built-in text, source, PDF and video previews use the same interface.

See the [feature gallery](https://kalidke.github.io/ship-of-tools/stable/features) for a short recording of each one. Lists marked 0.7.1 are new in that release; [What's new](https://kalidke.github.io/ship-of-tools/stable/whats-new) lists what each release has added since, newest first.

<p align="center"><img src="docs/src/assets/readme/sessions-crop.png" alt="Session rows in Sessions mode, coloured by work state" width="70%"></p>
<p align="center"><sub>Demo session rows tinted by work state: green working, red waiting for your answer, purple waiting on a job, blue done, gray idle.</sub></p>

## Install

Install frontend and backend on one Linux machine yourself:

```bash
curl -fsSL https://raw.githubusercontent.com/kalidke/ship-of-tools/main/scripts/install.sh | bash -s -- --local
```

Or start a coding-agent session (Claude Code or Codex) on the target machine and say:

```text
Install Ship of Tools: fetch https://raw.githubusercontent.com/kalidke/ship-of-tools/main/docs/INSTALL-AGENT.md and follow it.
```

Use `--backend <ssh-alias>` for a frontend here with the backend on a remote host, or `--be-only` for a headless backend.

To update a machine (Linux, macOS or Windows), tell a coding agent running there: fetch https://raw.githubusercontent.com/kalidke/ship-of-tools/main/docs/UPDATE-AGENT.md and follow it. That runbook is the one update procedure: what to ask the person who uses the computer, one command per system, and what each of its last lines (`PASS`, `ONE STEP LEFT` or `FAIL`) asks of you; a person can follow it by hand too.

Needs on every machine:
- **git, curl and tar.**
- **Julia 1.12 or newer**, on every role, not only the backend (installed with juliaup if missing; an existing juliaup only gets the 1.12 channel added, so the install ends with the one command to run, usually `juliaup default 1.12`, if your default channel is older; `SOT_JULIA_BIN`, if set, names the daemon's Julia and must meet the floor too).
- **Claude Code or Codex**, installed and logged in.
- **Frontend only:** Linux with glibc 2.35 or newer and a desktop session with a Vulkan driver (a `--be-only` backend is a static binary with no glibc floor).
- **A home directory on NFS** (or another remote filesystem) needs a systemd drop-in pointing the daemon's state root at local disk before sessions will start; see [A session will not start on a shared home](https://kalidke.github.io/ship-of-tools/stable/guide/troubleshooting#A-session-will-not-start-on-a-shared-home).

Optional on the backend machine: node/npm for typeset math, and poppler and ffmpeg for PDF and video previews (where a computer has none, the first such preview downloads a copy once).

What it touches:
- Everything goes under your home directory, mostly `~/.local/share/sot`, plus user lingering (`loginctl enable-linger`) so the user-level `sotd` systemd service keeps the backend running after logout on Linux.
- The Claude skills go into a folder of their own, `~/.sot-comm/claude-layer`, which only a session Ship of Tools starts (a row, or `ccb`) loads, except four onboarding skills (`sot-install`, `sot-setup`, `sot-statusline-setup`, `sot-gh-auth`) that stay in your global `~/.claude/skills` because you run them before any row exists; the work-state hooks are carried by that same session, so a `claude` you start yourself sees neither. Two mail hooks (the end-of-turn check and the subagent guard) are merged into your `settings.json` and `~/.claude-auth/<name>/settings.json`. An install removes the skills and hooks an earlier release put in your own folders only where they are exact copies of what it shipped; anything else of yours stays.
- Codex gets four global skills in `~/.codex/skills`. On Unix the installer also writes the work-state plugin in `~/.agents/plugins` and, when Codex is installed, registers it with `codex plugin add`. Each row launch enables a cached plugin with seven skills on Unix or six on Windows. Windows keeps its row hooks in that same plugin.
- Sessions start their agent with fixed permission flags: Claude Code in auto mode; Codex with approvals, the sandbox and hook trust all bypassed (`--dangerously-bypass-approvals-and-sandbox --dangerously-bypass-hook-trust`). What each setting means is in [How agent sessions are launched](https://kalidke.github.io/ship-of-tools/stable/start/install#How-agent-sessions-are-launched).
- There is no uninstall script; removal is manual, with the commands in [Uninstall](https://kalidke.github.io/ship-of-tools/stable/start/install#install-uninstall).

No isolated mode yet: try it under a separate user account or in a VM. See [What the installer changes](https://kalidke.github.io/ship-of-tools/stable/start/install#install-footprint).

The full list, Windows, source builds and updating are in [Install details](https://kalidke.github.io/ship-of-tools/stable/start/install).

## First session

Run `sot-launch` (or the desktop entry). Then:

| Key | What happens |
|---|---|
| `s`, then `[+ create new]` | Start a session in a project directory ([Quickstart](https://kalidke.github.io/ship-of-tools/stable/start/quickstart)) |
| `f` / `m` | Files mode / Modules mode in the navigation pane; the preview follows the cursor |
| `Ctrl+j` | Show the Julia REPL, again for full height, again to hide it |
| `Ctrl+?` / `F1` | The focused pane's actions / the searchable Help drawer |

The full walkthrough is [Your first session](https://kalidke.github.io/ship-of-tools/stable/start/tour); every key is in [Keybindings](https://kalidke.github.io/ship-of-tools/stable/ref/keybindings).

## Extend

A preview for a new file type is a small Julia package: a `FileType` subtype, a `matches` method and a `preview` method, with no Rust changes. A third-party plugin currently loads only from a source checkout, not from a release install; see [Discovery](https://kalidke.github.io/ship-of-tools/stable/extend/discovery).
The [documentation home](https://kalidke.github.io/ship-of-tools/stable/) has a short CSV example, and the [HDF5 preview tutorial](https://kalidke.github.io/ship-of-tools/stable/extend/hdf5) walks through a full one.

## Status

In active development. Linux and Windows; a headless server runs on Linux only, and macOS runs as a frontend to a Linux backend (experimental). See [Platforms](https://kalidke.github.io/ship-of-tools/stable/start/install#platforms).

## Contributing

Read the [contributing guide](https://kalidke.github.io/ship-of-tools/stable/contributing) before opening a PR; design decisions are in [`docs/history/adr/`](docs/history/adr/).

## License

Dual-licensed: [AGPL-3.0-or-later](LICENSE), with a commercial license available for products and services that cannot meet the AGPL's source-sharing terms. Details in [LICENSING.md](LICENSING.md).
