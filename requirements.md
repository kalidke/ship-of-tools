# Ship of Tools — an Agentic Julia Development Environment — Requirements

*Draft v0.1 — problem and requirements only. Implementation choices are deliberately deferred.*

## Problem

Working with a Julia codebase — whether you wrote it yourself, an LLM wrote it, or you have just landed in someone else's repo — the developer's bottleneck is **comprehension**, not text manipulation. Conventional IDEs surface files and lines well but expose structure, types, runtime outputs, and the underlying math poorly. This hurts onboarding, code review, and debugging in any context, and is especially acute in LLM-assisted development, where the human never builds understanding line by line.

## Goal

A keyboard-driven Julia development environment built to be driven by AI agents: the agents write, run, and surface code while the developer steers, watches, and reviews. It preserves the conventional mechanics of finding, viewing, editing, and running any `.jl` file with a persistent REPL, and layers a **concept explorer** on top — letting a developer move fluidly between levels of abstraction (project, module, type, function, outputs, math). The LLM has a dual role: it writes and edits code, and it maintains the concept-explorer artifacts so they stay in sync with the codebase as it evolves.

## Users and scope

- Single user.
- One project at a time. A project is flexible in definition but is typically a git repository.
  *Status: the built system runs many rows, each on its own project root, at once.*
- Cross-platform: must run on Windows and Linux.
- Local and remote operation are both supported, and must offer the same user experience.

## Functional requirements

### Code authoring and execution

- The LLM is the primary author of code. The user may also edit code directly.
- The user must be able to find, view, edit, and run any `.jl` file in the project using only the keyboard.
- The user must be able to dispatch code to the REPL at multiple granularities.
- A persistent Julia REPL must be available throughout a session.

### Document authoring

- The user must be able to author markdown documents (such as PRDs) directly in the environment.

### File navigation and inspection

- The user must be able to navigate the entire project filesystem by keyboard alone.
- The environment must render previews of project files at appropriate fidelity for their type, beginning with PNG images, and including markdown, MP4 video, and JSON. Other figure and structured-data formats are within scope and may be added incrementally.
- The user must be able to pin a file to a persistent view that updates as the file changes on disk.

### Concept explorer

- The system must support inspection of, at a minimum: source code, type structure, program outputs, project and module structure, and mathematical content.
  *Status: source, project and module structure are built (Files and Modules modes); type, output and math inspection are not built.*
- The LLM must maintain — and keep current with the codebase — artifacts capturing project intent, module purpose, type meaning, function contracts, mathematical derivations, and data shapes.
- The user must be able to move between levels of abstraction, from project overview down to specifics, without leaving the environment.
- When a project has no existing concept-explorer artifacts (for example, when first opening an unfamiliar repo), generating them is the LLM's responsibility.

### Multi-agent operation

- Multiple LLM agents must be able to work on the project simultaneously without interfering with each other's in-progress changes.
- The user must be able to start, pause, resume, and stop agents.
- The user must always be able to see what each active agent is doing and what state it is in.
- The user must be able to inspect, after the fact, any agent's actions, reasoning, and outputs in enough detail to verify the work.
- The user must be able to compare, accept, or discard each agent's work product.
  *Status: not built.*

### LLM mediation and control

*Status: the agents are Claude Code and Codex sessions, each running in its own row; the user directs them from the window. An in-app orchestrator chat is NOT BUILT.*

- The LLM is the user's primary means of operating the environment beyond core editor and REPL interactions.
- Decisions about which actions require user confirmation are the LLM's responsibility. The environment does not impose its own permission tiers, sandboxes, or rule-based action gating.

#### The agent sees what the user selects

- Text the user selects in a view of a project file is known to the agent of that project's session: the file, the lines and the text, without copying, pasting or typing a reference. Clearing the selection, selecting in another file or session, or closing the window withdraws it. The agent is told only what the file holds at those lines.
- An agent with no such channel is told nothing, and the window says the selection was not shared.
  *Status: built for Claude rows and Unix Codex rows in the text preview, as source lines in a rendered Markdown preview, and on a PDF page as the selected words with their page, which the daemon checks against the page's words its kernel reads (no person has used the PDF share yet). Package, launcher and Linux daemon tests with stub agents cover sharing and withdrawal. A real window still needs to verify delivery in fresh and resumed Codex sessions and in Claude Code. Windows remains unverified. The default row shares nothing and says nothing.*

#### The agent sees what the user draws

- The user can draw in the preview pane: on a blank canvas, or over an image the pane shows (a figure, a plot, a photograph of an optical setup, a page of a PDF) to explain it. The ink stays where it was drawn on the image when the user zooms or pans.
- The agent of that project's session sees the drawing without copying, pasting or typing a reference: over an image, as one picture of the image with the ink on it; over a PDF page, as one picture of that page with the ink on it, with the file and the page named. Erasing the drawing, showing another file, switching session or closing the window stops it being shared with the agent's later messages; showing the image or the canvas again shares it again.
- Drawing is done with the mouse: holding the left button down draws, and holding the right button down erases; turning drawing on and off, undo and clearing all the ink have keys. An agent that cannot take a drawing is told nothing, and the window says the drawing was not shared.
  *Status: built in the window, the daemon and the wire for Claude Code rows and, since 2026-11-22, Codex rows on Unix; proved by the unit tests of each side, not yet through a real window and a real agent. A PDF page is built the same way (2026-11-23), with one drawing per session as for pictures, and no person has drawn on one yet.*

#### The project chat

A session on the hub whose project folder is mapped to a channel of the lab's Slack workspace has a chat in the window: the person reads the channel (newest at the bottom, older pages on request, one thread at a time) and posts to it or to a thread under their own name, marked as sent from Ship of Tools. A post is sent once; when its outcome is unknown the window says so and never sends it again by itself. The channel's other members use Slack; the environment stays single-user. *Status: built in the window's Chat drawer against the hub's daemon (reading, older pages, one thread, posting under the person's name, selection and copy), in first use since 0.7.1-rc.3; a channel's messages reaching the row's agent as mail, built, with the recovery of missed posts, and the row's agent replying in the channel or the message's thread under its own name (`sot-fe chat post`), built; a Codex row is woken by the mail through Codex's own queue, never by typing, built against a stand-in and not yet seen on a live row; figures are not built.*

A session's agent may delete a post its project's Slack app made in its own project's channel (its own posts, and those of earlier sessions of the same project), with the files the app posted with it, and nothing in another project's channel, only when the session's owner has explicitly asked it to (asked by the maintainer on 2026-11-24 for the message, and on 2026-11-26 for its files). No delete reaches a channel other than the one mapped to the asking session's own project folder. *Status: built (`sot-fe chat delete <ts> [--thread <ts>]`): the daemon admits a delete only for the channel of the asking row's own project, from a connection that is not a window's and names that row and the handle bound to it (any program of the same account can read both, so this is attribution and accident-proofing among one account's programs, not a security boundary). It reads the message itself and deletes only a message the app posted, so a message a person typed or another app posted is refused by the daemon's own check, not by Slack's; then it judges each file the message names and deletes the app's own files that the app can see shared in that post alone, the files first and the message last, each step once, so a delete that stops partway is finished by asking again. A file a person uploaded, or one the app can see shared anywhere else, is kept and the command says so; a share the app cannot see (a direct message, or a channel it is not in) is not known to it, so such a file is deleted with the post. The owner's permission is a rule of the session's instructions, which the daemon cannot check; proved against a stand-in Slack that plays what Slack was measured to do on 2026-11-26, and not yet on a live hub (the checks are listed in `docs/defects.md`, CHAT-DELETE-UNMEASURED). Open: a grant the daemon enforces (a standing one the person sets and withdraws, or one per message).*

### The home base

On the maintainer's decision of 2026-12-15, a web page the person names (`[home] page`, a path on the hub) can fill
the whole window, and one key (`Primary+Shift+h`) cuts between it and the native window as it was left. Enter on one of
the person's own sessions in the page shows that session natively. The page belongs to the person, not to this
repository: the window ships only the means to show it. A second step, decided the same day, shows a web file of the
project in the preview pane where it shows text today. *Status: the key, the cut and the grant are built in the
window against a recording stand-in for the view and the page opens in the browser everywhere for now, since no
platform's view is built yet; the second step is not built.*

### Window and layout management

- The layout system must accommodate both ultrawide displays and small laptop displays (16:10) without per-device reconfiguration by the user.
- All layout operations must be possible from the keyboard.

## Quality requirements

### Reliability

- File navigation, content inspection, the editor, the REPL, and watch views must continue to function when the LLM service is unavailable.
- All static content — anything written to disk in the project — must survive a restart of the environment. In-memory state (REPL bindings, agent conversations, live processes) is not required to persist.

### Responsiveness

- Interactive operations — navigation, opening files, dispatching code to the REPL, switching views — must feel immediate.
- Long-running operations such as agent tasks may run in the background for arbitrary durations, including hours.

### Remote and local parity

- The user experience on a remote project must be indistinguishable from a local project: same surfaces, same capabilities, same interaction feel.

### Future-proofing

The system must avoid the following assumptions, all of which are expected to become limiting within the next year:

- A single LLM model or provider.
- Short-running operations only.
- Text-only inputs and outputs; visual artifacts must flow in both directions.
- A fixed tool surface available to the LLM.
- A single task or session active at a time.

## Out of scope

- Manual coding as the primary workflow. The LLM writes code; the user may intervene.
- IDE features whose purpose is to support manual authoring of code: language servers, completion, linting, formatting, refactoring tooling, and graphical debuggers.
- Mouse-driven interaction, except drawing in the preview pane and selecting text to copy.
- Multi-user or collaborative use of the environment.
- First-class environment surfaces for runtime value inspection, dataflow visualization, and execution tracing. The user accesses runtime values through the REPL itself.
- A configuration surface specified at the requirements level. Configuration will be opinionated by design and is treated as an implementation concern.

## Deferred to implementation

These were raised during requirements discussion and are intentionally not specified here:

- The format, location, and update discipline of concept-explorer artifacts.
- The coordination model among parallel agents and the mechanism by which they are isolated.
- The specific bridge between the LLM and the REPL — what it can read, inject, and inspect.
- The window-management model that satisfies the layout requirements.
- The transport and architecture of the local-and-remote-parity experience.
- The configuration mechanism by which user preferences are expressed to the LLM.

## Amendment 2026-07-05 — distribution is in scope (ADR 0030)

This document originally predated any distribution story; going public made
one load-bearing. The following are now **in scope**, governed by ADR 0030
(and its clone-install amendment):

- **Public releases**: versioned, tag-driven, prebuilt binaries for Linux and
  Windows (macOS experimental), CI-gated by artifact smoke tests, a Julia
  env resolve+load check, and a full-history secret scan.
- **Installation**: a scripted installer (interactive or flag-driven) laying
  down binaries plus a repo checkout pinned at the release tag — the checkout
  doubles as the product's resource tree and its in-app manual.
  *Status: built for Linux, macOS (scripts/install.sh) and Windows (scripts/install.ps1); both run the release's own
  `sotd install`.*
- **Self-update**: installed instances detect, download, verify, and stage
  new releases; apply is staged-next-launch with rollback.

Unchanged: multi-user/collaborative use of one environment instance stays
out of scope; "distribution" means many single-user installs, not a shared
deployment.

## Amendment 2026-12-16: a workspace shared between installs

On 2026-12-16 the maintainer decided that the people of a lab share a workspace (nodes, tasks, rights) through a
protocol of its own, with its own server in a separate repository, and that Ship of Tools is the first client of that
protocol. Each person still runs their own install, and one environment instance stays single-user: what is shared
lives on the workspace server, and an install reaches it through its client crate, `rust/shared/`.
