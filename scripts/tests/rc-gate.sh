#!/usr/bin/env bash
# rc-gate.sh <checkout> <logdir> [cap [line]]
#
# The rc gate as concurrent jobs under one cap (default 10). Linux only. It
# covers what the old full gate covered: the Rust workspace tests (the four
# slow binaries split per test), the doc tests, the windows-gnu and darwin
# cross checks, the three clippy lines of rust.yml (lib-bins, all-targets with the test-children config, and the
# all-targets line for x86_64-pc-windows-gnu over sot-capsule, sot-backend and sot-webview, which finds Windows-only test code from Linux),
# every Julia suite, and the shell suites; not the tests release-gate.yml runs (the gate-* rows of .github/test-shards.txt:
# the ones that sleep on the clock and the page test that needs a prepared depot), unless RCG_FULL is set; and, when the tree differs from `line` (a commit-ish; always when none is given)
# under scripts/, comm/ or agents/, scripts/tests/under-bash.sh under a bash 3.2.57 that scripts/tests/bash32.sh builds
# once and keeps under /scratch/<user>, as release-gate.yml's bash32-linux job runs it (there one step with no option, everything in series; here the scans are one job and each suite another); and, with RCG_FULL set, the daemon lifetime
# harness as release-gate.yml's Linux job runs it, built in CARGO_TARGET_DIR/daemon-lifetime, since its features (the capsule's phase barriers, the daemon's
# faults) would replace the `sotd` and `sot-capsule` the other jobs run.
#
# Runs as the main process of its own test container: scripts/tests/in-container.sh UNIT -- bash rc-gate.sh ...
# (exit 2 otherwise). Reads HOME, PATH (only for `command -v cargo`, `julia` and `node`),
# XDG_RUNTIME_DIR (the container's private folder) and CARGO_TARGET_DIR (required); forwards JULIA_DEPOT_PATH (to the
# Julia suites and the Rust tests, whose WGL page test adds WGLMakie from it), SSH_AUTH_SOCK and
# CARGO_PROFILE_DEV_DEBUG when set. The gate's julia is the Julia binary `julia` starts, asked once under the runner's
# HOME and named on summary.txt's third line: the Julia suites and the lifetime harness run it, and the Rust jobs get its
# folder on their PATH, as rust.yml's test jobs get setup-julia's, so a test daemon runs it (`support::julia_binary`).
# Both gate entries hold the target's gate.lock with flock for their whole run, acquired inside the container before
# setup or builds. A second gate using that target fails immediately and names the folder.
# CARGO_TARGET_DIR is the gate's alone while it runs: its jobs run the binaries in it (the
# tests.tsv paths, `sotd`, `sot-capsule`), and summary.txt's first line names one head and tree; a build of another
# checkout into it would replace them mid-run. It belongs to one checkout for good: the first run names that checkout in
# <target>/rc-gate-checkout, and a run for any other checkout is refused (exit 2) before anything is built, since cargo
# keys a workspace crate by its path inside the workspace and trusts file times, so a second tree built into one target
# can run the first tree's binaries. Every job gets the container's private XDG_RUNTIME_DIR and no
# DBUS_SESSION_BUS_ADDRESS, and a HOME of its own, <logdir>/home, with XDG_CONFIG_HOME, XDG_STATE_HOME and CLAUDE_CONFIG_DIR
# under it and CARGO_HOME and RUSTUP_HOME named as the runner has them, so a test that reaches the runner's real home
# fails here as it would on a hosted runner, and cannot touch the fleet's live files, so no test scope reaches the user's systemd manager. Needs jq. Exit 2 on bad args;
# otherwise 0 (130 if interrupted) and the verdict is in <logdir>/summary.txt: it ends in ALLDONE, or ALLDONE FAILED
# when any job's rc is nonzero, the job runner failed, a job never ran, the run was interrupted, or a test left a
# process behind (any process left in the container). Every job's result file starts as `unrun`, so a job that never
# ran cannot pass; each job's command has a 1200 s end (the lifetime harness 3600 s; the builds none). The container's
# end kills what is left.
# A scoped run (RCG_SCOPE=<base>) ends ALLDONE SCOPED, never ALLDONE, and says its base and pieces on `scoped` and `scope` lines.
# ALLDONE means every rc line is 0; the rc lines say which job failed. A container stopped from outside SIGKILLs
# rc-gate, so summary.txt gets no ALLDONE line; a summary without one is a failed run.
# A shell suite's result and log are named by its path in the checkout with / as - (comm-tests-test-temp-files), so
# two suites with one basename keep their own verdicts.
# A selected Rust job's result is zero only when its exact body completed successfully. A missing,
# ignored-only or mismatched body produces a failed result even if the executable exited zero.
# Ignored names from split binaries are reported as skipped and are not ordinary jobs. The checked job
# results alone decide ALLDONE or ALLDONE FAILED, and the summary sums no test counts: a test that re-runs its binary
# prints the child's own libtest summary into the job's log, so a sum of summary lines miscounts.

SELF=$(readlink -f "$0")
source "$(dirname "$SELF")/lib-test-body.sh" || exit 2
source "$(dirname "$SELF")/lib-gate-scope.sh" || exit 2
TO=(timeout -k 10 1200)
# The clippy lines compile every crate again as clippy sees it, and under-bash.sh runs the hermetic shell suites once more, each as a job.
LNT=(timeout -k 10 2400)
# The lifetime harness runs every case one at a time: 963 s inside a whole gate and 1035 s alone, on a shared test
# host. So it has an end of its own, inside the 75 min rust.yml gives its job.
LTO=(timeout -k 10 3600)
SPLIT=(capsule_workspaces comm_wake lane_bridge fe_client)
JULIA_PKGS=(core julia/kernel julia/repl julia/plugins/pdf-file julia/plugins/video-file julia/mods/AgentsView)

envs() {
  D=$RCG_D L=$RCG_L
  local hm=$L/home
  # one home for every job, the runner's real one named only for the toolchains
  HE=(HOME="$hm" XDG_CONFIG_HOME="$hm/.config" XDG_STATE_HOME="$hm/.local/state" CLAUDE_CONFIG_DIR="$hm/.claude")
  CE=(env -i "${HE[@]}" CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}" PATH="$RCG_JULIA_DIR:${RCG_NODE_DIR:+$RCG_NODE_DIR:}$RCG_CARGO_DIR:${RCG_TOOLS:+$RCG_TOOLS:}/usr/bin:/bin" TMPDIR=/tmp CARGO_TARGET_DIR="$CARGO_TARGET_DIR"
    XDG_RUNTIME_DIR="$XDG_RUNTIME_DIR"
    ${CARGO_PROFILE_DEV_DEBUG:+CARGO_PROFILE_DEV_DEBUG="$CARGO_PROFILE_DEV_DEBUG"}
    ${JULIA_DEPOT_PATH:+JULIA_DEPOT_PATH="$JULIA_DEPOT_PATH"})
  # SOT_TEST_SOTD: the sotd the workspace build just made, so installer-apply.sh's real-sotd cases run in the gate.
  # SOTD_BIN: the same binary for the Julia jobs, whose install test runs the installed comm wrappers (sotd comm).
  SE=(env -i "${HE[@]}" PATH="${RCG_NODE_DIR:+$RCG_NODE_DIR:}${RCG_TOOLS:+$RCG_TOOLS:}/usr/bin:/bin" XDG_RUNTIME_DIR="$XDG_RUNTIME_DIR" SOT_TEST_SOTD="$CARGO_TARGET_DIR/debug/sotd" ${SSH_AUTH_SOCK:+SSH_AUTH_SOCK="$SSH_AUTH_SOCK"})
  JE=(env -i "${HE[@]}" PATH="$RCG_JULIA_DIR:${RCG_TOOLS:+$RCG_TOOLS:}/usr/bin:/bin" XDG_RUNTIME_DIR="$XDG_RUNTIME_DIR" SOTD_BIN="$CARGO_TARGET_DIR/debug/sotd" SOT_REPL_SIGNAL_TESTS=1 ${JULIA_DEPOT_PATH:+JULIA_DEPOT_PATH="$JULIA_DEPOT_PATH"})
}

st() { echo "$1 start $(date +%H:%M:%S) load $(cut -d' ' -f1-3 /proc/loadavg) cargo=$(pgrep -c cargo)" >> "$L/summary.txt"; }
rc() { echo "$1 rc=$2 ${3:-}" >> "$L/summary.txt"; }
# a step's verdict: its result file (swept at the end) and its summary line
fin() { echo "$2" > "$L/steps/$1.rc"; rc "$1" "$2"; }
# shell_key <path>: a shell suite's result and log name, its path in the checkout with / as -
shell_key() {
  local k=${1#"$D/"}
  k=${k%.sh}
  echo "${k//\//-}"
}

# logged OUT ERR CMD...: CMD with its standard output and error in a folder of its own in the container's private folder
# (XDG_RUNTIME_DIR, on this host's own disk), appended to OUT and ERR (ERR may be OUT: one stream, in order) when CMD
# ends; the status is CMD's. Every job runs its command so. The logs folder is wherever the caller reads it, often the
# network home, where each close of a written file waits for the file server to commit it (NFS flushes on every close),
# and a child closes the standard streams it inherited as it sets up its own, so a test's bound on that setup would time
# the file server. A job's log so holds only its header line until its command ends.
logged() {
  local out=$1 err=$2 o r
  shift 2
  o=$(mktemp -d "$XDG_RUNTIME_DIR/rc-gate-job-XXXXXX") || return 2
  if [ "$err" = "$out" ]; then
    "$@" > "$o/out" 2>&1
  else
    "$@" > "$o/out" 2> "$o/err"
  fi
  r=$?
  cat "$o/out" >> "$out"
  [ "$err" = "$out" ] || cat "$o/err" >> "$err"
  rm -rf "$o"
  return "$r"
}

job_julia() {
  local p s
  st julia
  if want julia root; then
    if [ -f "$D/Project.toml" ]; then
      logged "$L/julia-root.log" "$L/julia-root.log" "${TO[@]}" "${JE[@]}" julia --project="$D" -e 'using Pkg; Pkg.test()'
      fin julia-root $?
    else
      fin julia-root 101
    fi
  fi
  # Pkg.resolve first: the scratch clone keeps the untracked manifests of earlier runs, and instantiate alone refuses one
  # older than its project (a dependency the tree gained since).
  for p in "${JULIA_PKGS[@]}"; do
    want julia "$p" || continue
    s=julia-${p//\//-}
    [ -f "$D/$p/Project.toml" ] || { fin "$s" 101; continue; }
    logged "$L/$s.log" "$L/$s.log" "${TO[@]}" "${JE[@]}" julia --project="$D/$p" -e 'using Pkg; Pkg.resolve(); Pkg.instantiate(); Pkg.test()'
    fin "$s" $?
  done
}

# doc_crates: the crates a scoped run asks doc tests of: the touched ones that have a library target (cargo ends
# "no library targets found" for a crate that has none), decided from the crate itself
doc_crates() {
  local _ c
  while read -r _ c; do
    if [ -f "$D/rust/$c/src/lib.rs" ] || grep -q '^[[:space:]]*\(\[[[:space:]"]*lib\b\|lib\.\)' "$D/rust/$c/Cargo.toml" 2> /dev/null; then echo "$c"; fi
  done < <(grep '^rust ' <<< "$RCG_SCOPE_SEL")
}

job_cargo_chain() {
  local M="$D/rust/Cargo.toml" r c
  if ! narrow || [ -n "$(doc_crates)" ]; then
    st rust-doc
    r=0
    if narrow; then
      # a scoped run tests the touched crates' doc tests only
      while read -r c; do
        logged "$L/rust/doc.log" "$L/rust/doc.log" \
          "${TO[@]}" "${CE[@]}" cargo test --manifest-path "$D/rust/$c/Cargo.toml" --locked --doc --no-fail-fast || r=$?
      done < <(doc_crates)
    else
      logged "$L/rust/doc.log" "$L/rust/doc.log" \
        "${TO[@]}" "${CE[@]}" cargo test --manifest-path "$M" --workspace --locked --doc --no-fail-fast
      r=$?
    fi
    echo "$r" > "$L/rust/doc.rc"
    rc rust-doc "$r"
  fi
  st win-check
  logged "$L/win-check.log" "$L/win-check.log" "${TO[@]}" "${CE[@]}" CC_x86_64_pc_windows_gnu=gcc AR_x86_64_pc_windows_gnu=ar \
    cargo check --manifest-path "$M" --target x86_64-pc-windows-gnu -p sot-capsule -p sot-backend -p sot-frontend -p sot-webview --locked &&
  logged "$L/win-check.log" "$L/win-check.log" "${TO[@]}" "${CE[@]}" CC_x86_64_pc_windows_gnu=gcc AR_x86_64_pc_windows_gnu=ar \
    cargo check --manifest-path "$M" --target x86_64-pc-windows-gnu -p sot-backend -p sot-capsule -p sot-webview --all-targets --locked
  fin win-check $?
  st darwin-check
  # no Apple clang here and check links nothing: ring's build script gets a stand-in compiler that writes empty objects
  logged "$L/darwin-check.log" "$L/darwin-check.log" \
    "${TO[@]}" "${CE[@]}" CC_aarch64_apple_darwin="$D/scripts/tests/cc-stub.sh" AR_aarch64_apple_darwin=ar \
    cargo check --manifest-path "$M" --target aarch64-apple-darwin -p sot-capsule -p sot-backend -p sot-chat --all-targets --locked
  fin darwin-check $?
  st release-features-check
  # no shipped binary resolves sot-chat's test-support: the check, and its faults put in (--prove); every run, scoped or not
  logged "$L/release-features-check.log" "$L/release-features-check.log" \
    "${TO[@]}" "${CE[@]}" bash "$D/scripts/tests/release-features-check.sh" --prove "$D/rust"
  fin release-features-check $?
}

# job_lint <line>: one of rust.yml's clippy lines, run from rust/ as the workflow runs it. The all-targets lines read
# rust/clippy-tests (CLIPPY_CONF_DIR), the test-children rule; the windows line finds cfg(windows) test code from Linux (the
# frontend's tree-sitter needs a cross C compiler, so it is left to the hosted leg). The helper line builds and lints the
# Linux web view helper (its `helper` feature, which no other line builds), in both forms, through the script that stands in
# for missing development packages; it is skipped, saying so, where the WebKitGTK 4.1 runtime is not installed.
job_lint() {
  local feats=sot-frontend/test-pane-timing,sot-frontend/test-window-close,sot-backend/daemon-lifetime-faults
  local deny=(-A clippy::all -D clippy::disallowed_methods)
  local conf=CLIPPY_CONF_DIR=$D/rust/clippy-tests cmd=()
  st "lint-$1"
  cd "$D/rust" || { fin "lint-$1" 2; return; }
  case $1 in
    lib-bins)
      cmd=("${LNT[@]}" "${CE[@]}" cargo clippy --workspace --exclude vt100-ctt --lib --bins --locked -- -A clippy::all -D clippy::disallowed_methods) ;;
    all-targets)
      cmd=("${LNT[@]}" "${CE[@]}" "$conf" cargo clippy --workspace --exclude vt100-ctt --all-targets --features "$feats" --locked -- "${deny[@]}") ;;
    windows-tests)
      cmd=("${LNT[@]}" "${CE[@]}" "$conf" CC_x86_64_pc_windows_gnu=gcc AR_x86_64_pc_windows_gnu=ar \
        cargo clippy -p sot-capsule -p sot-backend -p sot-webview --target x86_64-pc-windows-gnu --all-targets \
        --features sot-backend/daemon-lifetime-faults --locked -- "${deny[@]}") ;;
    helper)
      if [ "$(uname -s)" != Linux ] || { ! [ -e "/usr/lib/$(uname -m)-linux-gnu/libwebkit2gtk-4.1.so.0" ] && ! pkg-config --exists webkit2gtk-4.1; }; then
        echo "skipped: no WebKitGTK 4.1 runtime on this computer" > "$L/lint-$1.log"
        fin "lint-$1" 0
        return
      fi
      cmd=("${LNT[@]}" "${CE[@]}" bash -c 'd=$1; shift
        "$d/scripts/build-webview-helper.sh" clippy -p sot-webview --features helper --lib --bins --locked -- "$@" &&
          CLIPPY_CONF_DIR=$d/rust/clippy-tests "$d/scripts/build-webview-helper.sh" clippy -p sot-webview --features helper --all-targets --locked -- "$@"' _ "$D" "${deny[@]}") ;;
    *) echo "rc-gate: no lint line $1" > "$L/lint-$1.log"; fin "lint-$1" 2; return ;;
  esac
  logged "$L/lint-$1.log" "$L/lint-$1.log" "${cmd[@]}"
  fin "lint-$1" $?
}

# job_under_bash parse | <suite path>: scripts/tests/under-bash.sh under the bash 3.2.57 the main flow names in RCG_BASH32;
# the scans alone, or one suite alone
job_under_bash() {
  local k args=()
  case $1 in
    parse) k=under-bash-parse; args=(--parse-only) ;;
    *) k=under-bash-$(shell_key "$D/$1"); args=(--no-parse -- "$1") ;;
  esac
  st "$k"
  cd "$D" || { fin "$k" 2; return; }
  logged "$L/$k.log" "$L/$k.log" "${LNT[@]}" "${SE[@]}" bash scripts/tests/under-bash.sh "$RCG_BASH32" "${args[@]}"
  fin "$k" $?
}

job_shell() {
  local k
  k=$(shell_key "$1")
  logged "$L/$k.log" "$L/$k.log" "${TO[@]}" "${SE[@]}" bash "$@"
  fin "$k" $?
}

job_installer_publish() {
  local scenario=$1 key=installer-publish-$1
  st "$key"
  logged "$L/$key.log" "$L/$key.log" "${TO[@]}" "${SE[@]}" \
    python3 "$D/scripts/tests/installer-publish-guard.py" --repo "$D" --scenario "$scenario" \
      --sotd "$CARGO_TARGET_DIR/debug/sotd" --sot "$CARGO_TARGET_DIR/debug/sot" \
      --capsule "$CARGO_TARGET_DIR/debug/sot-capsule"
  fin "$key" $?
}

# job_install_smoke: the release run's Linux install smoke (install-smoke.sh, fresh-local: a fresh install and a repair run,
# each judged by its verdict line; then pair: a window's computer and its server, in both orders) on a pack made here from the gate's own build of this checkout: the three binaries the
# main flow built, the unit, and the checkout's sot-apply, under the version the built sotd says. The smoke's installs go
# to a scratch home under the job's own folder (TMPDIR), which goes with the job (where that folder is tmpfs the smoke
# moves its scratch to /var/tmp and removes it at its own exit); the git fetch of the pack's commit comes
# from this checkout through git's own url rewrite. The Julia depot is the one the gate was started with, as the Julia
# jobs get it: the smoke's home is not the gate's, so without it the installer's environments would resolve cold. The
# result is the smoke's own status.
job_install_smoke() {
  local key=install-smoke w r
  st "$key"
  w=$(mktemp -d "$XDG_RUNTIME_DIR/rc-gate-smoke-XXXXXX") && mkdir "$w/tmp" || { fin "$key" 2; return; }
  logged "$L/$key.log" "$L/$key.log" "${TO[@]}" "${SE[@]}" TMPDIR="$w/tmp" ${JULIA_DEPOT_PATH:+JULIA_DEPOT_PATH="$JULIA_DEPOT_PATH"} PATH="$RCG_JULIA_DIR:${RCG_TOOLS:+$RCG_TOOLS:}/usr/bin:/bin" GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0="url.$D.insteadOf" \
    GIT_CONFIG_VALUE_0="https://github.com/kalidke/ship-of-tools" bash -c '
      set -eu
      d=$1 w=$2 t=$3
      v=$("$t/debug/sotd" --version | cut -d" " -f2)
      n=sot-$v-linux-x86_64
      mkdir -p "$w/pack" "$w/stage/$n"
      cp "$t/debug/sotd" "$t/debug/sot" "$t/debug/sot-capsule" "$d/deploy/sotd.service" "$w/stage/$n/"
      cp "$d/scripts/sot-apply.sh" "$w/stage/$n/sot-apply"
      tar -czf "$w/pack/$n.tar.gz" -C "$w/stage" "$n"
      for s in fresh-local pair; do bash "$d/scripts/tests/install-smoke.sh" "$s" "$w/pack" "$d"; done' _ "$D" "$w" "$CARGO_TARGET_DIR"
  r=$?
  rm -rf "${w:?}"
  fin "$key" $r
}

# job_lifetime: the daemon lifetime harness as rust.yml's Linux job runs it: Pluto's environment prepared in the gate's
# depot with one notebook run (fixtures/warm_pluto.jl) and handed to the cases, then every case one at a time, the Julia
# ones on the gate's julia
job_lifetime() {
  local log=$L/rust/daemon_lifetime-faults.log pkg=$D/rust/backend warm=$L/lifetime-warm r
  echo "     Running ($RCG_LIFETIME) load $(cut -d' ' -f1 /proc/loadavg)" > "$log"
  mkdir -p "$warm" && cp "$pkg/tests/daemon_lifetime/fixtures/notebook.jl" "$warm/" &&
    (cd "$D" && logged "$L/lifetime-warm.log" "$L/lifetime-warm.log" "${TO[@]}" "${JE[@]}" julia --startup-file=no \
      --project=julia/pluto rust/backend/tests/daemon_lifetime/fixtures/warm_pluto.jl "$warm/notebook.jl")
  r=$?
  if [ "$r" -eq 0 ]; then
    (cd "$pkg" && logged "$log" "$L/rust/daemon_lifetime-faults.stderr" "${LTO[@]}" "${CE[@]}" CARGO_MANIFEST_DIR="$pkg" \
      SOT_JULIA_BIN="$RCG_JULIA_DIR/julia" SOT_L2_PLUTO_MANIFEST="$D/julia/pluto/Manifest.toml" \
      SOT_LIFETIME_KEEP_DIR="$L/lifetime-keep" "$RCG_LIFETIME" --include-ignored --test-threads=1)
    r=$?
  fi
  echo "$r" > "$L/rust/daemon_lifetime-faults.rc"
}

# job_test <key> <exe> <pkgdir> [test]
job_test() {
  local key=$1 exe=$2 pkg=$3 t=${4:-} log r
  log=$L/rust/$key.log
  echo "     Running ($exe) load $(cut -d' ' -f1 /proc/loadavg)" > "$log"
  (cd "$pkg" && logged "$log" "$L/rust/$key.stderr" "${TO[@]}" "${CE[@]}" CARGO_MANIFEST_DIR="$pkg" "$exe" \
    ${t:+--exact "$t" --format pretty --color never --show-output --test-threads=1})
  r=$?
  if [ -n "$t" ]; then
    if test_body_check "$t" "$r" "$log"; then r=0; else r=$?; fi
  fi
  echo "$r" > "$L/rust/$key.rc"
}

# job_part <key> <exe> <pkg> <args>: one cut of a binary by libtest filters, a row of .github/test-shards.txt as the hosted shards run it
job_part() {
  local key=$1 exe=$2 pkg=$3 log r
  local -a args
  read -ra args <<< "$4"
  log=$L/rust/$key.log
  echo "     Running ($exe) load $(cut -d' ' -f1 /proc/loadavg)" > "$log"
  (cd "$pkg" && logged "$log" "$L/rust/$key.stderr" "${TO[@]}" "${CE[@]}" CARGO_MANIFEST_DIR="$pkg" "$exe" "${args[@]}")
  r=$?
  echo "$r" > "$L/rust/$key.rc"
}

# one exactly-one-row lookup in tests.tsv; sets exe and pkg
row_for() {
  local r
  r=$(awk -F'\t' -v n="$1" '$1==n' "$L/tests.tsv")
  [ -n "$r" ] && [ "$(wc -l <<< "$r")" -eq 1 ] || return 1
  IFS=$'\t' read -r _ exe pkg <<< "$r"
}

# emit <key> <line> [resultfile]: once per key; the result starts as unrun. A result file emitted under two keys is
# refused (exit 2) before any job runs: the second job would overwrite the first one's verdict.
declare -A EMITTED RESULT
emit() {
  [ -n "${EMITTED[$1]:-}" ] && return
  EMITTED[$1]=1
  if [ -n "${3:-}" ]; then
    [ -n "${RESULT[$3]:-}" ] && { echo "rc-gate: result $3 emitted twice" >&2; exit 2; }
    RESULT[$3]=1
    echo unrun > "$3"
  fi
  printf '%s\n' "$2"
}
emit_bin() {
  local key; key=$(basename "$1")
  emit "bin:$1" "$(printf 'bin\t%s\t%s\t%s' "$key" "$1" "$2")" "$L/rust/$key.rc"
}
emit_one() {
  local key; key=$(basename "$1")__${3//:/_}
  emit "one:$1:$3" "$(printf 'one\t%s\t%s\t%s\t%s' "$key" "$1" "$2" "$3")" "$L/rust/$key.rc"
}
emit_part() {
  local key=$1__$2
  emit "part:$key" "$(printf 'part\t%s\t%s\t%s\t%s' "$key" "$3" "$4" "$5")" "$L/rust/$key.rc"
}
emit_shell() {
  local name; name=$(basename "$1" .sh)
  emit "shell:$1" "$(printf 'shell\t%s' "$name"; printf '\t%s' "$@")" "$L/steps/$(shell_key "$1").rc"
}

# shell_group <suite path>: the scope piece a shell suite belongs to
shell_group() {
  case $1 in
    "$D"/comm/*) echo comm ;;
    "$D"/agents/*) echo agents ;;
    *) echo scripts ;;
  esac
}
shell_wanted() { want shell "$(shell_group "$1")"; }
# crate_wanted <package dir of a test binary>: the scope selects its crate
crate_wanted() { want rust "$(basename "$1")"; }

producer() {
  local k tgt t n exe pkg f s out lrc ignored irc prc
  local -A LISTED SPLIT_EXE SPLIT_PKG
  local SHELL_ALL=()
  # shell suites: all of them, listed here and emitted at step 5
  for f in "$D"/comm/tests/test-*.sh "$D"/agents/tests/test-*.sh; do
    SHELL_ALL+=("$f")
  done
  SHELL_ALL+=("$D/scripts/tests/installer-state.sh" "$D/scripts/tests/installer-wrapper.sh" "$D/scripts/tests/installer-apply.sh" "$D/scripts/tests/installer-shared-home.sh" "$D/scripts/tests/test-topology-plan.sh" "$D/scripts/tests/test-test-body.sh" "$D/scripts/tests/test-bash32.sh" "$D/scripts/tests/test-build-webview-helper.sh" "$D/scripts/tests/test-release-cut.sh" "$D/scripts/tests/test-pre-push.sh" "$D/scripts/tests/test-publish-guard-setup.sh" "$D/scripts/tests/test-publish-guard-entries.sh")

  [ -n "${RCG_LIFETIME:-}" ] && emit lifetime lifetime
  # a job the scope does not select has no result file at all; one it selects starts as unrun
  want julia root && echo unrun > "$L/steps/julia-root.rc"
  for s in "${JULIA_PKGS[@]}"; do want julia "$s" && echo unrun > "$L/steps/julia-${s//\//-}.rc"; done
  want_kind julia && emit julia julia
  { ! narrow || [ -n "$(doc_crates)" ]; } && echo unrun > "$L/rust/doc.rc"
  echo unrun > "$L/steps/win-check.rc"
  echo unrun > "$L/steps/darwin-check.rc"
  echo unrun > "$L/steps/release-features-check.rc"
  emit cargo-chain cargo-chain
  emit_shell "$D/scripts/tests/test-defects-check.sh" # docs/defects.md: every run, scoped or not
  # the suite that proves lib-gate-scope.sh's lists: every whole run, and a scoped one that yields `gate scope-suite`; its job is
  # a shell job like the rest (SE: env -i, so none of this run's RCG_ variables reach the suite's own runs of this script)
  want gate scope-suite && emit_shell "$D/scripts/tests/test-rc-gate-scope.sh"
  for s in lib-bins all-targets windows-tests helper; do emit "lint:$s" "$(printf 'lint\t%s' "$s")" "$L/steps/lint-$s.rc"; done
  if [ -n "${RCG_BASH32:-}" ]; then
    [ "${RCG_UB_PARSE:-1}" = 0 ] || emit under-bash:parse "$(printf 'under-bash\tparse')" "$L/steps/under-bash-parse.rc"
    if [ "${RCG_UB_SUITES:-1}" != 0 ]; then
      while IFS= read -r s; do
        shell_wanted "$D/$s" && emit "under-bash:$s" "$(printf 'under-bash\t%s' "$s")" "$L/steps/under-bash-$(shell_key "$D/$s").rc"
      done < <(cd "$D" && bash scripts/tests/under-bash.sh --list)
    fi
  fi
  for s in fresh repair; do
    narrow && ! want shell scripts && ! want_kind rust && continue
    emit "installer-publish:$s" "$(printf 'installer-publish\t%s' "$s")" "$L/steps/installer-publish-$s.rc"
  done
  # the install smoke runs on the installer's own piece: every path the scope maps to `shell scripts` (lib-gate-scope.sh)
  want shell scripts && emit install-smoke install-smoke "$L/steps/install-smoke.rc"
  [ "$BUILD_RC" -eq 0 ] && st rust-workspace

  # list the four slow binaries; a split binary runs only per test
  if [ "$BUILD_RC" -eq 0 ]; then
    for n in "${SPLIT[@]}"; do
      if ! row_for "$n"; then
        echo "split-missing $n" >> "$L/summary.txt"; fin "split-$n" 101; continue
      fi
      crate_wanted "$pkg" || continue
      EMITTED["bin:$exe"]=1
      (cd "$pkg" && "${TO[@]}" "${CE[@]}" CARGO_MANIFEST_DIR="$pkg" "$exe" --list --format terse) \
        > "$L/$n.all.list" 2> "$L/$n.list.log"
      lrc=$?
      (cd "$pkg" && "${TO[@]}" "${CE[@]}" CARGO_MANIFEST_DIR="$pkg" "$exe" --list --ignored --format terse) \
        > "$L/$n.ignored.list" 2>> "$L/$n.list.log"
      irc=$?
      if [ "$lrc" -ne 0 ] || [ "$irc" -ne 0 ]; then
        echo "split-missing $n: list exits $lrc/$irc" >> "$L/summary.txt"; fin "split-$n" 101; continue
      fi
      out=$(python3 - "$L/$n.all.list" "$L/$n.ignored.list" <<'PYLIST'
import sys

def names(path):
    rows = [line[:-6] for line in open(path).read().splitlines() if line.endswith(': test')]
    if len(rows) != len(set(rows)):
        raise ValueError('duplicate listed test')
    return rows

try:
    complete, ignored = (names(path) for path in sys.argv[1:])
    if not complete or not set(ignored).issubset(complete):
        raise ValueError('empty or inconsistent complete/ignored lists')
    print('\n'.join(name for name in complete if name not in set(ignored)))
except (OSError, ValueError) as error:
    print('split listing: ' + str(error), file=sys.stderr)
    sys.exit(101)
PYLIST
      )
      prc=$?
      if [ "$prc" -ne 0 ]; then
        echo "split-missing $n: invalid listing" >> "$L/summary.txt"; fin "split-$n" 101; continue
      fi
      while IFS= read -r ignored; do
        [[ $ignored = *': test' ]] || continue
        echo "split-skipped $n/${ignored%: test}" >> "$L/summary.txt"
      done < "$L/$n.ignored.list"
      [ -n "${RCG_FULL:-}" ] || out=$(python3 "$D/scripts/tests/shards.py" gated "$n" <<< "$out")
      LISTED[$n]=$out
      SPLIT_EXE[$n]=$exe SPLIT_PKG[$n]=$pkg
    done
  fi

  # a binary the table cuts by filters (the hosted shards' cuts; a SPLIT binary is cut per test) runs as those cuts
  if [ "$BUILD_RC" -eq 0 ]; then
    while IFS=$'\t' read -r s _ tgt f; do
      [[ " ${SPLIT[*]} " == *" $tgt "* ]] && continue
      if row_for "$tgt"; then
        if crate_wanted "$pkg"; then
          EMITTED["bin:$exe"]=1
          emit_part "$tgt" "$s" "$exe" "$pkg" "$f"
        fi
      else
        echo "part-missing $tgt" >> "$L/summary.txt"; fin "part-$tgt" 101
      fi
    done < <(python3 "$D/scripts/tests/shards.py" parts ${RCG_FULL:+all})
  fi

  st shell-suites
  # a scoped group with no suite in the tree is a failure, not a pass
  if narrow; then
    for k in comm agents scripts; do
      want shell "$k" || continue
      n=0
      for f in "${SHELL_ALL[@]}"; do [ -e "$f" ] && [ "$(shell_group "$f")" = "$k" ] && n=$((n + 1)); done
      [ "$n" -gt 0 ] || { echo "scope-missing shell $k" >> "$L/summary.txt"; fin "scope-shell-$k" 101; }
    done
  fi
  for f in "${SHELL_ALL[@]}"; do
    shell_wanted "$f" || continue
    if [ "$(basename "$f")" = test-test-body.sh ]; then
      if [ "$BUILD_RC" -eq 0 ] && row_for test_body_fixture; then
        emit_shell "$f" --all "$exe"
      else
        fin "$(shell_key "$f")" 101
      fi
    else
      emit_shell "$f"
    fi
  done
  [ "$BUILD_RC" -eq 0 ] || return 0
  # the tests that read files outside their own crate (gate_tree_tests): every run, scoped or whole, checks that each row
  # still selects a test in the built binaries (a renamed, gated or ignored test would otherwise fail the first run that
  # triggers it); a scoped run whose paths yield the row's piece also runs it, whatever crates were selected, because the
  # crate that changed is not the crate whose test reads it. A whole binary is the ordinary job.
  local piece _file lst sel w t i=0 go
  while read -r piece _file n f; do
    i=$((i + 1))
    go=0; narrow && want tree "$piece" && go=1
    if ! row_for "$n"; then echo "tree-missing $n" >> "$L/summary.txt"; fin "tree-$n" 101; continue; fi
    if [ -z "$f" ]; then
      [ "$go" -eq 1 ] || continue
      if [ -z "${RCG_FULL:-}" ] && python3 "$D/scripts/tests/shards.py" gate-whole "$n"; then
        echo "tree-skipped $n: a gate-* shard runs it whole" >> "$L/summary.txt"; continue
      fi
      emit_bin "$exe" "$pkg"; continue
    fi
    # the listed tests that contain a filter, not ignored, and not the release gate's alone; none is a failure
    lst=$(cd "$pkg" && "${TO[@]}" "${CE[@]}" CARGO_MANIFEST_DIR="$pkg" "$exe" --list --format terse 2> /dev/null < /dev/null | sed -n 's/: test$//p')
    (cd "$pkg" && "${TO[@]}" "${CE[@]}" CARGO_MANIFEST_DIR="$pkg" "$exe" --list --ignored --format terse 2> /dev/null < /dev/null | sed -n 's/: test$//p') > "$L/tree-ignored.list"
    sel=$(for w in $f; do grep -F -- "$w" <<< "$lst"; done | sort -u | grep -vxFf "$L/tree-ignored.list")
    [ -n "${RCG_FULL:-}" ] || sel=$(python3 "$D/scripts/tests/shards.py" gated "$n" <<< "$sel")
    if [ -z "$sel" ]; then echo "tree-missing $n: no test is selected by $f" >> "$L/summary.txt"; fin "tree-$n-$i" 101; continue; fi
    [ "$go" -eq 1 ] && ! crate_wanted "$pkg" || continue
    while IFS= read -r t; do emit_one "$exe" "$pkg" "$t"; done <<< "$sel"
  done < <(gate_tree_tests)
  for n in "${SPLIT[@]}"; do
    [ -n "${LISTED[$n]:-}" ] || continue
    while IFS= read -r t; do
      emit_one "${SPLIT_EXE[$n]}" "${SPLIT_PKG[$n]}" "$t"
    done <<< "${LISTED[$n]}"
  done
  while IFS=$'\t' read -r n exe pkg; do
    crate_wanted "$pkg" || continue
    [ -n "${RCG_FULL:-}" ] || ! python3 "$D/scripts/tests/shards.py" gate-whole "$n" || continue
    emit_bin "$exe" "$pkg"
  done < "$L/tests.tsv"
}

# The jobs start longest first, from the wall times of the last run kept in $CARGO_TARGET_DIR/rc-gate-times.tsv (one
# `key<TAB>seconds` line per job). A job's key is unique to it and the same from build to build, so it names a test binary by
# its target (the hash in its file name changes) and a shell suite by its path: `bin:comm_wake`, `one:comm_wake:<test>`.
RCG_TIMES=$CARGO_TARGET_DIR/rc-gate-times.tsv
# timekey <job line>: sets REPLY to the job's key
timekey() {
  local k a b c d t
  IFS=$'\t' read -r k a b c d _ <<< "$1"
  case $k in
    bin|one) t=$(awk -F'\t' -v e="$b" '$2 == e {print $1; exit}' "$L/tests.tsv" 2> /dev/null); REPLY=$k:${t:-$a}${d:+:$d} ;;
    shell) REPLY=$k:${b#"$D/"} ;;
    *) REPLY=$k${a:+:$a} ;;
  esac
}
# order_listing: the job lines on stdin, a job the times file does not name first (in their order), then the named ones,
# the longest first; a line of the file that is not `key<TAB>seconds` (under ten digits) is ignored
order_listing() {
  local line
  while IFS= read -r line; do
    timekey "$line"
    printf '%s\t%s\n' "$REPLY" "$line"
  done | awk -F'\t' -v tf="$RCG_TIMES" '
    BEGIN { while ((getline l < tf) > 0) { n = split(l, f, "\t"); if (n == 2 && f[1] != "" && length(f[2]) < 10 && f[2] ~ /^[0-9]+$/) t[f[1]] = f[2] } }
    { k = $1; sub(/^[^\t]*\t/, ""); printf "%d\t%d\t%d\t%s\n", (k in t), (k in t) ? t[k] : 0, NR, $0 }' |
    sort -t$'\t' -k1,1n -k2,2nr -k3,3n | cut -f4-
}
# merge_times: this run's measured jobs ($L/times/*) over the file; a job that did not run keeps its old time
merge_times() {
  cat "$RCG_TIMES" "$L"/times/* 2> /dev/null |
    awk -F'\t' 'NF == 2 && $1 != "" && length($2) < 10 && $2 ~ /^[0-9]+$/ { t[$1] = $2 } END { for (k in t) print k "\t" t[k] }' |
    sort > "$RCG_TIMES.new" && mv "$RCG_TIMES.new" "$RCG_TIMES"
}

if [ "${1:-}" = --job ]; then
  envs
  IFS=$'\t' read -r kind a b c d <<< "$2"
  case $kind in
    julia) job_julia ;;
    lifetime) job_lifetime ;;
    cargo-chain) job_cargo_chain ;;
    lint) job_lint "$a" ;;
    under-bash) job_under_bash "$a" ;;
    shell) job_shell "$b" ${c:+"$c" "$d"} ;;
    installer-publish) job_installer_publish "$a" ;;
    install-smoke) job_install_smoke ;;
    bin) job_test "$a" "$b" "$c" ;;
    one) job_test "$a" "$b" "$c" "$d" ;;
    part) job_part "$a" "$b" "$c" "$d" ;;
  esac
  timekey "$2"
  mkdir -p "$L/times" && printf '%s\t%s\n' "$REPLY" "$SECONDS" >> "$L/times/$$"
  exit 0
fi

if [ "${1:-}" = --pipeline ]; then
  envs
  BUILD_RC=$RCG_BUILD_RC
  set -o pipefail
  # the listing is taken whole before any job starts, so a refused listing (emit's exit 2) starts no job
  listing=$(producer) || exit $?
  order_listing <<< "$listing" | xargs -d '\n' -n 1 -P "$2" bash "$SELF" --job
  exit $?
fi

# ---- main flow ----
CAP=${3:-10}
if [ $# -lt 2 ] || [ -z "${CARGO_TARGET_DIR:-}" ] || ! [[ $CAP =~ ^[1-9][0-9]*$ ]]; then
  echo "usage: CARGO_TARGET_DIR=... rc-gate.sh <checkout> <logdir> [cap >= 1 [line]]" >&2
  exit 2
fi
# One target per checkout, for good: the first run names its checkout in the target; a run for another is refused.
D=$(cd "$1" && pwd) || exit 2
# A scope is asked for, and refused, before anything is locked, enrolled or built.
gate_scope_resolve "$D" rc-gate || exit 2
source "$(dirname "$SELF")/lib-gate-target.sh" || exit 2
gate_target_lock || exit 2
CLAIM=$CARGO_TARGET_DIR/rc-gate-checkout
if [ -e "$CLAIM" ] && [ "$(cat "$CLAIM")" != "$D" ]; then
  echo "rc-gate: $CARGO_TARGET_DIR holds the build of $(cat "$CLAIM"); give $D a target of its own" >&2
  exit 2
fi
mkdir -p "$CARGO_TARGET_DIR" && printf '%s\n' "$D" > "$CLAIM" || exit 2
# The checkout argument is the enrollment target; --job and --pipeline return above this point.
bash "$D/scripts/setup-publish-guard.sh" "$D" || exit $?
R=/sys/fs/cgroup; [ -e "$R/cgroup.controllers" ] || R=/sys/fs/cgroup/unified
CG=$R$(sed -n 's/^0:://p' /proc/self/cgroup)
[ -r "$CG/cgroup.procs" ] || { echo "rc-gate: needs a cgroup v2 control group" >&2; exit 2; }
mapfile -t P < "$CG/cgroup.procs"
[ "${P[*]}" = "$$" ] || { echo "rc-gate: run it as the main process of its own container: scripts/tests/in-container.sh UNIT -- bash $SELF ..." >&2; exit 2; }
[ -z "${DBUS_SESSION_BUS_ADDRESS+x}" ] && [ -n "${XDG_RUNTIME_DIR-}" ] && [ ! -e "$XDG_RUNTIME_DIR/bus" ] &&
  [ ! -e "$XDG_RUNTIME_DIR/systemd" ] && [[ $CG == *.service ]] ||
  { echo "rc-gate: run it in a test container (in-container.sh without --user-manager): its jobs must reach no user manager and the container must end with it" >&2; exit 2; }
if [ -d "$2" ] && [ -n "$(ls -A "$2")" ]; then
  echo "rc-gate: logdir $2 exists and is not empty" >&2
  exit 2
fi
mkdir -p "$2" || exit 2
L=$(cd "$2" && pwd)
mkdir -p "$L/rust" "$L/steps" "$L/home" || exit 2
CARGO_BIN=$(command -v cargo) || { echo "rc-gate: cargo not found" >&2; exit 2; }
JULIA_BIN=$(command -v julia) || { echo "rc-gate: julia not found" >&2; exit 2; }
# The binary it starts, asked under the runner's HOME, where a juliaup launcher finds its installation: a launcher on the
# jobs' PATH would install a Julia from the network under each HOME a test makes.
JULIA_BIN=$(timeout 60 "$JULIA_BIN" --startup-file=no -e 'print(Base.julia_cmd()[1])') && [ -x "$JULIA_BIN" ] ||
  { echo "rc-gate: $(command -v julia) starts no Julia binary" >&2; exit 2; }
NODE_BIN=$(command -v node) || { echo "rc-gate: node not found" >&2; exit 2; }
[ -d "$D/rust/backend/sidecars/mathjax/node_modules" ] || { echo "rc-gate: run npm ci in rust/backend/sidecars/mathjax" >&2; exit 2; }
# jq and yacc that scripts/tests/gate-tools.sh made, for a host that lacks them: the folder leads the gate's own PATH and
# every inner environment's, when it exists; GATE_TOOLS_DIR names another. Nothing changes where it does not exist.
RCG_TOOLS=${GATE_TOOLS_DIR:-/scratch/$(id -un)/gate-tools/bin}
if [ -d "$RCG_TOOLS" ]; then PATH=$RCG_TOOLS:$PATH; else RCG_TOOLS=; fi
export RCG_TOOLS
command -v jq > /dev/null || { echo "rc-gate: jq not found" >&2; exit 2; }
PATH=/usr/bin:/bin command -v Xvfb > /dev/null || { echo "rc-gate: Xvfb not found in /usr/bin or /bin (the sotd sidecar tests start it)" >&2; exit 2; }
# The jobs get node and julia, each alone from a folder of its own (on the servers node's folder also holds real agent
# CLIs, and a julia in /usr/bin would put /usr/bin's node ahead of the node chosen here). Those two folders lead the Rust
# jobs' PATH, ahead of cargo's folder: it is wherever cargo is installed, and whatever else it holds is not the gate's.
mkdir -p "$L/bin" "$L/julia-bin" && ln -s "$NODE_BIN" "$L/bin/node" && ln -s "$JULIA_BIN" "$L/julia-bin/julia" || exit 2
# under-bash.sh runs under the cached bash 3.2.57 as a job for its scans (RCG_UB_PARSE) and a job per hermetic suite of
# the selected shell groups (RCG_UB_SUITES), as scripts/CLAUDE.md's "The local gate" says. A scoped run (RCG_SCOPE=<base
# commit-ish>, set as `env RCG_SCOPE=<base> bash rc-gate.sh ...` inside the container) narrows its test jobs to the pieces
# the paths differing from the base map to (lib-gate-scope.sh); it never runs with RCG_FULL.
LINE=${4:-}
if [ -n "$LINE" ]; then
  (cd "$D" && git rev-parse --verify -q "$LINE^{commit}" > /dev/null) || { echo "rc-gate: $LINE is no commit in $D" >&2; exit 2; }
fi
gate_ub_decide "$D" "$LINE" "$D/scripts/tests/bash32.sh" || exit 2
export RCG_UB_PARSE RCG_UB_SUITES
export RCG_BASH32
export RCG_D=$D RCG_L=$L RCG_CARGO_DIR=$(dirname "$CARGO_BIN") RCG_JULIA_DIR=$L/julia-bin RCG_NODE_DIR=$L/bin
envs
INTR=0
trap 'INTR=1' INT TERM HUP

echo "head $(git -C "$D" rev-parse HEAD) tree $(git -C "$D" rev-parse 'HEAD^{tree}')" > "$L/summary.txt"
echo "cap $CAP" >> "$L/summary.txt"
echo "julia $JULIA_BIN" >> "$L/summary.txt"
[ -z "${SKIPPED:-}" ] || echo "$SKIPPED" >> "$L/summary.txt"
# a scoped run says so on its own lines and ends ALLDONE SCOPED, never ALLDONE: it is not a whole run
gate_scope_summary >> "$L/summary.txt"

# every process in this container but rc-gate itself, read again after 5 s so one that is exiting is not counted
census() {
  local p f=$L/.census
  find "$CG" -name cgroup.procs -exec cat {} + > "$f"; mapfile -t P < "$f"
  for p in "${P[@]}"; do [ -d "/proc/$p" ] && [ "$p" != "$$" ] && { sleep 5; break; }; done
  find "$CG" -name cgroup.procs -exec cat {} + > "$f"; mapfile -t P < "$f"; rm -f "$f"
  for p in "${P[@]}"; do [ -d "/proc/$p" ] && [ "$p" != "$$" ] && echo "$p $(tr '\0' ' ' < "/proc/$p/cmdline" 2> /dev/null)"; done
}

T0=$(date +%s)
M=$D/rust/Cargo.toml
BUILD_RC=0
st build-install-binaries
"${CE[@]}" cargo build --manifest-path "$M" -p sot-backend -p sot-frontend -p sot-capsule \
  --bin sotd --bin sot --bin sot-capsule --locked > "$L/build-install-binaries.log" 2>&1
r=$?; rc build-install-binaries $r; [ $r -ne 0 ] && BUILD_RC=$r
: > "$L/tests.tsv"
if [ "$INTR" -eq 0 ]; then
  st rust-build
  "${CE[@]}" cargo test --manifest-path "$M" --workspace --locked --no-run --message-format=json \
    > "$L/rust-build.json" 2> "$L/rust-build.log"
  r=$?; rc rust-build $r; [ $r -ne 0 ] && BUILD_RC=$r
fi
if [ "$BUILD_RC" -eq 0 ] && [ "$INTR" -eq 0 ]; then
  if ! jq -r 'select(.reason=="compiler-artifact" and .profile.test==true and .executable!=null)
    | [.target.name, .executable, (.manifest_path|rtrimstr("/Cargo.toml"))] | @tsv' \
    "$L/rust-build.json" > "$L/tests.tsv" || ! [ -s "$L/tests.tsv" ]; then
    BUILD_RC=1
    rc rust-build 1 tests.tsv
  fi
fi
export RCG_BUILD_RC=$BUILD_RC
# The daemon lifetime harness's own build, with RCG_FULL only (release-gate.yml runs it otherwise); its result stays unrun,
# a failure, unless its job runs.
RCG_LIFETIME=
if [ "$INTR" -eq 0 ] && [ -n "${RCG_FULL:-}" ]; then
  echo unrun > "$L/rust/daemon_lifetime-faults.rc"
  st build-lifetime
  "${CE[@]}" CARGO_TARGET_DIR="$CARGO_TARGET_DIR/daemon-lifetime" cargo build --manifest-path "$M" -p sot-capsule \
    --features native-barrier --bin sot-capsule --locked > "$L/build-lifetime.log" 2>&1 &&
    "${CE[@]}" CARGO_TARGET_DIR="$CARGO_TARGET_DIR/daemon-lifetime" cargo test --manifest-path "$M" -p sot-backend \
      --features daemon-lifetime-faults --test daemon_lifetime --locked --no-run --message-format=json \
      > "$L/build-lifetime.json" 2>> "$L/build-lifetime.log"
  r=$?; rc build-lifetime $r
  [ $r -eq 0 ] && RCG_LIFETIME=$(jq -r 'select(.reason=="compiler-artifact" and .profile.test==true and .executable!=null)
    | .executable' "$L/build-lifetime.json")
fi
export RCG_LIFETIME

XS=130
if [ "$INTR" -eq 0 ]; then
  setsid bash "$SELF" --pipeline "$CAP" &
  PG=$!
  wait "$PG"
  XS=$?
  [ "$XS" -eq 0 ] && [ "$INTR" -eq 0 ] && census > "$L/leftovers.txt"
  merge_times
fi
# anything the tests left in the container is reported; the container's end kills it
LEFT=$(cat "$L/leftovers.txt" 2> /dev/null)
# the verdict is being written: from here no signal changes it
trap '' INT TERM HUP

# one sweep over every result file: a failure or a job that never ran is a failure
RC=0
NOTES=
UNRUN=0 STEPFAIL=0
for f in "$L"/rust/*.rc "$L"/steps/*.rc; do
  [ -e "$f" ] || continue
  v=$(cat "$f")
  case $f in
    "$L"/rust/*) [ "$v" = unrun ] && UNRUN=1
       [ "$v" = 0 ] || { RC=101; NOTES+="rust-failed $(basename "$f" .rc) $v"$'\n'; } ;;
    *) [ "$v" = unrun ] && { UNRUN=1; NOTES+="$(basename "$f" .rc) rc=unrun"$'\n'; }
       [ "$v" = 0 ] || STEPFAIL=1 ;;
  esac
done
[ "$BUILD_RC" -eq 0 ] || RC=$BUILD_RC
rc rust-workspace "$RC"
[ -n "$NOTES" ] && printf '%s' "$NOTES" >> "$L/summary.txt"
[ "$XS" -eq 0 ] || rc pipeline "$XS"
[ -z "$LEFT" ] || sed 's/^/leftover /' <<< "$LEFT" >> "$L/summary.txt"
# peak load from the samples every job start took
PEAK=$({ awk '$2 == "start" {print $5}' "$L/summary.txt"
  awk 'FNR == 1 && $1 == "Running" {print $NF}' "$L"/rust/*.log 2> /dev/null; } | sort -n | tail -n 1)
echo "end $(date +%H:%M:%S) load $(cut -d' ' -f1-3 /proc/loadavg) cargo=$(pgrep -c cargo) peak-load ${PEAK:-0} wall $(($(date +%s) - T0))s" >> "$L/summary.txt"
if [ "$RC" -eq 0 ] && [ "$STEPFAIL" -eq 0 ] && [ "$XS" -eq 0 ] && [ "$INTR" -eq 0 ] && [ "$UNRUN" -eq 0 ] &&
  [ -z "$LEFT" ]; then
  gate_verdict 0 >> "$L/summary.txt"
else
  gate_verdict 1 >> "$L/summary.txt"
fi
[ "$INTR" -eq 1 ] && exit 130
exit 0
