# comm/: messaging's shell side

Messaging's contract is `rust/backend/src/comm/CLAUDE.md`; the on-disk formats and the wire are `PROTOCOL.md` here.
Messaging itself is `sotd comm`; what lives here is the shell every installed script shares.

## Rules for the scripts here and the ones that source the library (agents', rows')
- They run under bash 3.2 and Git Bash: `scripts/tests/under-bash.sh` runs every hermetic suite under GNU bash 3.2.57
  in CI (`bash32-linux`) and under macOS's `/bin/bash`.
- Free text, and any value that may start with `/`, reaches jq on stdin and a native program as data, never as an
  argument Git Bash would rewrite (`comm/lib/comm-lib-base.sh`, free text and jq).
- A cleanup trap (an EXIT trap that removes or undoes what its shell holds) starts `trap "" HUP INT TERM`, ends with
  `sot_end_by_signal`, and its shell runs `sot_cleanup_signals` right after setting it (`comm/lib/comm-lib-base.sh`,
  cleanup traps); a test suite's own traps are the suite's.
- A tool whose steps follow its own output lines (the spawn, the despawn) runs `trap '' PIPE` and writes every line of
  its success path with `sot_say`, so a caller that stops reading never ends it between steps (`comm/lib/comm-lib-base.sh`,
  a reader that leaves). `sot_say` writes through `env printf`, a program, so a write the closed pipe refuses never
  stays in the shell's own output buffer, which macOS's bash 3.2 hands to every later command substitution
  (`agents/tests/test-despawn-resolve.sh` D6b, red on macOS only).
- A messaging function a script calls is the shell door's (`lib/comm-lib-sotd.sh`), which runs `sotd comm`: no script
  reads or writes the comm folder's registry, inboxes or cursors itself.

## Folders
- `adapters/`: what is installed into Claude Code and Codex: the messaging skills, the Codex hooks and plugin.
- `lib/`: the shell library every installed script sources (`comm-lib.sh`): its base helpers, the daemon client the
  agents' CLIs use (`comm-lib-client.sh`), and messaging's shell door to `sotd comm` (`comm-lib-sotd.sh`).
  A bare named pipe in `SOT_SOCKET` takes the `pipe:` route.
- `mail/`, `registry/`: the commands sessions type, thin wrappers over `sotd comm`.
  Windows PowerShell runs `registry/comm-windows.sh` with the absolute Git Bash path supplied to Codex.
  It keeps the project folder, puts Git's tools first in the child and clears inherited `SOT_FE_ENDPOINT`,
  `SOT_SPAWN_ENDPOINT` and the retired `SOT_COMM_ROW_HANDLE`. A command name cannot contain a path
  separator. `show-result` runs from `~/.local/bin` with the comm folder first on the path. Other commands
  run from the comm folder. Arguments pass through unchanged. A leading `--stdin-file` redirects input
  from a file and `--text-file` appends a text file's contents as the last argument. The Windows wrapper
  case in `rust/backend/tests/comm_cli.rs` checks both on Linux and Windows.
- `tests/`: the shell-side checks and the suites' shared harness (the home guard, the stager, the waits).
- `work_state/`: rows' work-state scripts and hooks (rust/backend/src/rows/CLAUDE.md); its subagent guard is
  messaging's.
- `bin-folders.txt`: the folders whose files install flat into `~/.sot-comm/bin`, in publish order (`lib` first).
