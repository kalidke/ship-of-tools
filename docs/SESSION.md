# Working in this repo as a session

The root `CLAUDE.md` sends every session here, in a row or outside any.

## Working in this repo
- Development runs in the `ship-of-tools` workspace row. The daemon's default row is a hidden anchor; nothing runs in
  it.
- `/worktree` (`agents/worktree/comm-worktree-new.sh <short>`) makes `<repo-parent>/worktrees/ship-of-tools-wt-<short>`
  on branch `wt/<short>` with its own session; `/worktree status|sync|clean` manage it.
- Window restart (ADR 0017; read it before any restart): `scripts/relaunch-sot.ps1` writes the relaunch sentinel and
  the Windows launcher respawns the window on exit 75 or 76. On Linux and macOS the installed all-in-one `sot-launch`
  respawns on 75 or 76 (a converge applies any pending update and respawns), and a window started by `scripts/launch-sot.sh` is not respawned.
- Releases follow the `release` skill and `scripts/release.sh`.
- A session's handoff is its recovery file, `dev/output/handoff-<handle>.md` (gitignored), written at milestones.

## Messaging between sessions
- Run `/sot-session-start` once when a session starts; its skill, `comm/adapters/claude/sot-session-start/SKILL.md`,
  says how to send, read and wait. The design of record is `docs/history/adr/0049-messaging-on-one-page.md`; the contract,
  with its known limits, is `comm/PROTOCOL.md`.
- A card in your person's Queue is for a decision that parks the work, raised by ending the turn with a closing block that opens with the `SITREP-QUESTION:` line; a
  question that clarifies what they meant, or offers a next step that is none of those kinds, is the reply: no marker, no stamp. The full rule is
  the work-state line printed at every session start.
- A subagent you launch uses no mail: nothing in its brief tells it to use mail; it reports to you, and you send.
