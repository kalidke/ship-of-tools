Part of rows: see ../../rust/backend/src/rows/CLAUDE.md (work-state).

Windows and Unix use the same five scripts and work-state writer. On Windows the first Codex prompt
can precede registration. Its five-minute turn mark carries the root pair as JSON after `codex:`.
A join from that mark commits a machine prompt and its owner together. Unix marks keep their session key.
See `case_windows_codex_join` and the installed commands in `rust/backend/tests/codex_windows.rs`.

The Codex row hooks pass the root event's nonempty conversation and turn ids through the environment to the
existing writes. `codex-turn.sh` also extracts a short session ID into `SOT_CODEX_HOOK_SESSION`
for [messaging's refusal warning](../../rust/backend/src/comm/CLAUDE.md), even when the turn ID is absent.
This key never authorizes a write.
A root prompt records the pair with its floor, clearing an earlier owner if either id is missing.
A permission, tool return or Stop whose UUIDv7 timestamp predates the owner leaves the registry untouched. The Stop mark checks before mail, with the same lock wait. An unreadable entry or a
missed lock lets the Stop continue. An older binary ignores the pair and the hooks keep their usual marker writes.
The final matching Stop drops the pair. The matching Interrupt also drops the floor, dialog and stop mark without
setting done. That write keeps only the session ID as `codex_interrupted`; the next root prompt clears it, even a
prompt whose IDs are missing. A child event follows the ordinary hook path. See rows' contract for incomplete input and switches.
