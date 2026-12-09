# rust/repl-host: the REPL host (part of sidecars)

Crate `sot-repl-host`, part of the sidecars subsystem (`../backend/src/sidecars/CLAUDE.md`, the section "The REPL", is
the REPL's contract; this page states what this crate guarantees). It holds the REPL child's one spawn recipe and the
wire of the lane over which a daemon will speak to a REPL host, a process that owns one REPL child; the host itself is
not built yet. It depends on `sot-sidecar-child` (the load path's separator), `sot-platform` (the identity exchange, the
runtime folder and the folder hash) and on nothing else of ours, and it names nothing of the daemon's: no row, no op,
no server. Only `sotd` (the backend) depends on it.

## Guarantees
1. **The REPL child has one recipe.** `recipe::load_path` and `recipe::command` are the only place the child's program,
   arguments, environment and working folder are spelled: `julia --project=<project> --startup-file=no -e <the shim's
   serve loop>`, in the project's folder, with `JULIA_LOAD_PATH` the project first, the shim project second and the
   default path last (the platform's separator), `SOT_WORKSPACE_ROOT` the project, `SOT_PREVIOUS_END` the notice when
   there is one, and its three streams piped. The daemon's REPL supervisor starts its child from it; the caller names
   the child's own folder and display (`ChildTmp::apply`) and starts it. Limit: the caller resolves the julia binary and
   the shim project, and checks the shim exists, before it asks.
2. **The hello is the one reply of the host exchange.** `wire::HostExchange` is the lane's identity exchange for
   platform's challenge (`IdentityExchange`): its request is one `host.attach` line naming the lane's integer
   (`wire::HOST`, 1), and exactly one complete `host.hello` line naming `pid` and `created` is the identity, kept for the
   caller (`HostExchange::hello`); trailing bytes, a second line, another op, bad JSON, a hello without `pid` or
   `created` and a line over `MAX_HELLO` (64 KiB) are `Foreign`, and a partial line is `Incomplete`. A hello's other
   fields default when absent, so a later field never makes an earlier hello foreign. Limit: the exchange judges the
   line, not the integer: whether the daemon speaks the host's `host` is the caller's question.

The wire also names the lane's endpoint for a REPL folder (`wire::endpoint`): `<runtime_dir>/repl-<hash>.sock` on Unix
and `\\.\pipe\sot-repl-<hash>` on Windows, the hash platform's `state_dir_hash` of the folder, which canonicalizes it, so
both sides name one endpoint for one folder.

## Calls in
`sot_sidecar_child::julia::load_path`; `sot_platform::identity::exchange::{IdentityExchange, ExchangeDecode}`,
`sot_platform::host::state_dir::{runtime_dir, state_dir_hash}`; serde, serde_json and tokio's `process::Command`.

## Calls out
`recipe::{load_path, command}` (sidecars' REPL supervisor, `rust/backend/src/sidecars/repl/supervisor.rs`);
`wire::{HostExchange, Hello, InFlight, endpoint, line}` and the op names (no caller yet).

## Does not
Resolve which julia runs (`sot-sidecar-child`), start a child, decide when a REPL ends, or know a row.

## Tests
| # | guarantee | test |
|---|---|---|
| 1 | one recipe | `rust/backend/src/sidecars/repl/project_tests.rs`: `repl_child_arguments_and_environment_match_selected_project` (a real Julia: the active project, the working folder, the load path's order, the workspace root and the parsed `--project` on every spawn route) |
| 2 | the hello is the one reply | `src/wire_tests.rs`: `the_hello_is_the_one_reply_of_the_host_exchange` |
