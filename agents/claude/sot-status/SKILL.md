---
name: sot-status
description: One command for the whole Ship of Tools system — every host, its daemon, its rows, its attached clients. Use for "system state", "sot status", "host info", "show me the hosts", "which frontends", "what is attached".
---

# sot-status — the whole system, one command

```bash
"${SOTD_BIN:-sotd}" status
```

In Windows PowerShell choose one line and check `$LASTEXITCODE`. The first two ask
for the live report, the third lists declarations and the fourth asks the local daemon.

```powershell
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" sotd status
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" sotd status --json
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" sotd topology status
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" sot-fe version
```

Declared (from `hosts.toml`, the one list) fused with LIVE (asked of every
reachable daemon right now): HOST, DECLARED (hub/daemon/frontend/shell/
sampled/monitor-only), DAEMON (build + up, or unreachable WITH the reason —
a declared host is never just missing from the table), ROWS (count by
phase), CLIENTS (each attached client as `role@host`, the active frontend
marked `ACTIVE`), UPDATE (what that daemon says of its own update: up to
date and when it was checked, a release found, preparing, ready and what
applies it, not applied or off with the reason; `not reported` for a daemon
older than 0.7.4, `-` where no daemon answered), then a final line naming
the hub's own active frontend. `--json` for a script.

**Read the table — never a log, never a systemd unit state.** A session
being "live on the relay" is derived from the hub's own client roster
(a `bridge`-role connection declaring that host), which is exactly what
`"${SOTD_BIN:-sotd}" status` already did for you; a unit can be green while the thing
behind it is dead.

`"${SOTD_BIN:-sotd}" topology status` is a DIFFERENT, narrower command — declared only, no
network I/O, safe to run from a shell profile. Reach for `"${SOTD_BIN:-sotd}" status` for
"what's actually happening"; reach for `"${SOTD_BIN:-sotd}" topology status` only when you want
the raw declared list with nothing asked.

`sot-fe version` still answers the single-daemon question ("what build is
THIS box's daemon, who's attached to it") — see the `sot-comm` skill.
