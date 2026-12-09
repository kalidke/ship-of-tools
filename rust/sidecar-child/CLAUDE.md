# rust/sidecar-child: what a Julia child the daemon starts carries (part of sidecars)

Crate `sot-sidecar-child`, part of the sidecars subsystem: its contract, guarantees and tests are
`rust/backend/src/sidecars/CLAUDE.md` (guarantees 1, 11, 14 and 15 are this crate's code). This page says only what the
crate owns and rests on.

Owns: the Julia the daemon resolves (`julia`: `resolve_bin`, `load_path`, `JuliaError`) and what each child of Julia
carries with it (`child`): its own temporary folder in the process's held folder and its removal (`ChildTmp`,
`remove_own`, `sweep_gone`), its stderr tail (`StderrTail`, `Start`, `last_lines`; `Start::kept` for an owner that reads the lines itself, as the
REPL's daemon does from its host) and, on Linux, its own X display and
the end of every process that holds its cookie (`display`). The kernel, the REPL, Pluto, MathJax's helper and the daemon's
update prepare use it.

Rests on: `sot-containment` (a display's server is contained under the `Signal` its owner gives), `sot-platform` (the
held folder, the test helpers) and `sot-protocol` (`ChildLines`). It calls nothing of the daemon's: no module of `sotd`,
no row, no op.

Does not: start a Julia child (each owner does, in its own supervisor), decide when a child ends, or hold a policy of any
owner.

Test fixtures: the feature `test-support` builds `test_support`, the fixtures the tests here and the backend's sidecar
tests share (`isolated`, `executable`, `within`, the X display probes, `ENV_TEST_LOCK` and `EnvGuard`). It is never in an
installed build: the backend names it in its dev-dependencies only, and this crate's own tests get it through the
self-referential dev-dependency.
