# rust/repl-host: the REPL host (part of sidecars)

Crate `sot-repl-host`, part of the sidecars subsystem (`../backend/src/sidecars/CLAUDE.md`, the section "The REPL", is
the REPL's contract; this page states what this crate guarantees). It holds the REPL child's one spawn recipe; the REPL
host, a process that owns one REPL child, is not built yet. It depends on `sot-sidecar-child` (the load path's
separator) and on nothing else of ours, and it names nothing of the daemon's: no row, no op, no server. Only `sotd` (the
backend) depends on it.

## Guarantees
1. **The REPL child has one recipe.** `recipe::load_path` and `recipe::command` are the only place the child's program,
   arguments, environment and working folder are spelled: `julia --project=<project> --startup-file=no -e <the shim's
   serve loop>`, in the project's folder, with `JULIA_LOAD_PATH` the project first, the shim project second and the
   default path last (the platform's separator), `SOT_WORKSPACE_ROOT` the project, `SOT_PREVIOUS_END` the notice when
   there is one, and its three streams piped. The daemon's REPL supervisor starts its child from it; the caller names
   the child's own folder and display (`ChildTmp::apply`) and starts it. Limit: the caller resolves the julia binary and
   the shim project, and checks the shim exists, before it asks.

## Calls in
`sot_sidecar_child::julia::load_path`; tokio's `process::Command`.

## Calls out
`recipe::{load_path, command}` (sidecars' REPL supervisor, `rust/backend/src/sidecars/repl/supervisor.rs`).

## Does not
Resolve which julia runs (`sot-sidecar-child`), start a child, decide when a REPL ends, or know a row.

## Tests
| # | guarantee | test |
|---|---|---|
| 1 | one recipe | `rust/backend/src/sidecars/repl/project_tests.rs`: `repl_child_arguments_and_environment_match_selected_project` (a real Julia: the active project, the working folder, the load path's order, the workspace root and the parsed `--project` on every spawn route) |
