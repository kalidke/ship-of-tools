#!/usr/bin/env bash
# installer-entry.sh -- "update sot from the repo" on Unix: the bootstrap (scripts/install.sh) end to end, and sotd
# install's refusals end to end. Sourced by installer-state.sh (its check helpers and $WORK), never run.
#
# The bootstrap runs under a stub curl that serves a fake release from a folder and logs every URL; the pack's sotd is a
# stand-in that says what it was run with. Its guarantees: a tag's own installer runs (the channel picks the tag), every
# file of a pack matches SHA256SUMS before anything of it runs, and every exit ends in one verdict line. The refusals run
# the real sotd (SOT_TEST_SOTD) as the pack's: a refused install writes nothing. Bash 3.2: no mapfile, no assoc arrays.

ENTRY_SRC="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
ENTRY_TOOLS="$WORK/entry-tools"; mk_tools "$ENTRY_TOOLS" tar gzip tr ls
# One fake release per tag under $d/rel/<tag>/, served by the stub curl; the tag installer a prelude fetches records the
# environment it was run in (or, with $d/rel/real-installer, is this tree's own install.sh). The release listing answers
# the file $d/rel/api-body when there is one, else one entry named by $d/rel/newest; its status is $d/rel/api-code for a
# request with no token and $d/rel/api-code-token for one that carries an Authorization header (200 when absent), and a
# status outside 2xx ends as curl -f does: the status after the newline of -w, exit 22.
entry_fixture() {  # <d>
    local d="$1"
    mkdir -p "$d/home" "$d/stubs" "$d/rel"
    : > "$d/net.log"
    cat > "$d/stubs/curl" <<STUB
#!/bin/sh
echo "curl \$*" >> "$d/net.log"
out=""; url=""; auth=""
while [ \$# -gt 0 ]; do case "\$1" in -o) out="\$2"; shift ;; -H) case "\$2" in Authorization*) auth=1 ;; esac; shift ;; -w) shift ;; http*) url="\$1" ;; esac; shift; done
case "\$url" in
    */releases/latest) printf 'https://github.com/o/r/releases/tag/%s' "\$(cat "$d/rel/latest")" ;;
    *api.github.com*)
        code=200; f="$d/rel/api-code"; [ -z "\$auth" ] || f="$d/rel/api-code-token"
        [ ! -f "\$f" ] || code="\$(cat "\$f")"
        case "\$code" in 2*) ;; *) printf '\n%s' "\$code"; exit 22 ;; esac
        if [ -f "$d/rel/api-body" ]; then cat "$d/rel/api-body"; else printf '[{"tag_name": "%s"}]' "\$(cat "$d/rel/newest")"; fi
        printf '\n%s' "\$code" ;;
    *raw.githubusercontent.com*/scripts/install.sh) [ ! -f "$d/rel/real-installer" ] || { cp "$ENTRY_SRC/scripts/install.sh" "\$out"; exit 0; }
        t="\${url%/scripts/install.sh}"; t="\${t##*/}"; printf 'echo "tag-installer \$SOT_INSTALL_TAG \$SOT_INSTALL_IMPLICIT \$*" >> "$d/net.log"; echo "PASS: Ship of Tools %s at x on this computer"\n' "\$t" > "\$out" ;;
    */releases/download/*) f="\${url##*/download/}"; cp "$d/rel/\$f" "\$out" 2>/dev/null || exit 22 ;;
    *) exit 6 ;;
esac
STUB
    chmod +x "$d/stubs/curl"
}
# A pack in $d/rel/<tag>/ whose sotd stand-in answers --version and `install --help`, records an install's arguments and
# the pack folder's names, and ends it as STUB_LINE and STUB_RC say. <kind>: good, norun (a sotd that cannot start), old
# (a sotd with no install), slow (an install that runs until a TERM, then says so and prints its verdict).
entry_pack() {  # <d> <tag> [kind]
    local d="$1" tag="$2" v="${2#v}" kind="${3:-good}" top r
    top="sot-$v-$TGT"; r="$d/rel/$tag"
    mkdir -p "$r/x/$top"
    case "$kind" in
        norun) printf '#!/bin/sh\necho "loader: GLIBC_2.99 not found (required by sotd)" >&2\nexit 1\n' > "$r/x/$top/sotd" ;;
        old) printf '#!/bin/sh\ncase "$1" in --version) echo "sotd %s (abc 2026-01-01, protocol 2)" ;; *) echo "Usage: sotd [OPTIONS]" ;; esac\n' "$v" > "$r/x/$top/sotd" ;;
        slow) cat > "$r/x/$top/sotd" <<SD
#!/bin/sh
case "\$1 \$2" in
    "--version "*) echo "sotd $v (abc 2026-01-01, protocol 3)"; exit 0 ;;
    "install --help") echo "Usage: sotd install --pack <folder> [options]"; exit 0 ;;
esac
trap 'kill "\$sp" 2>/dev/null; echo "sotd got TERM" >> "$d/net.log"; echo "FAIL: comm: stopped"; exit 143' TERM
sleep 30 & sp=\$!
echo "sotd \$*" >> "$d/net.log"
wait "\$sp"
SD
        ;;
        *) cat > "$r/x/$top/sotd" <<SD
#!/bin/sh
case "\$1 \$2" in
    "--version "*) echo "sotd $v (abc 2026-01-01, protocol 3)"; exit 0 ;;
    "install --help") echo "Usage: sotd install --pack <folder> [options]"; exit 0 ;;
esac
echo "sotd \$* [\$(ls "\$3" | tr '\n' ' ')]" >> "$d/net.log"
echo "\${STUB_LINE:-PASS: Ship of Tools $v at abc on this computer}"
exit "\${STUB_RC:-0}"
SD
        ;;
    esac
    chmod +x "$r/x/$top/sotd"
    tar -czf "$r/$top.tar.gz" -C "$r/x" "$top"
    printf '0123456789abcdef0123456789abcdef01234567\n' > "$r/COMMIT"
    ( cd "$r" && sha256_of "$top.tar.gz" COMMIT > SHA256SUMS )
}
# The bootstrap as a person runs it: its output in ENTRY_OUT, its exit code in ENTRY_RC. [VAR=value...] before the args.
entry_run() {  # <d> [VAR=value...] [install.sh args...]
    local d="$1"; shift
    local envs=()
    while [ $# -gt 0 ]; do case "$1" in *=*) envs+=("$1"); shift ;; *) break ;; esac; done
    ENTRY_RC=0
    ENTRY_OUT="$(env -i HOME="$d/home" PATH="$d/stubs:$ENTRY_TOOLS" TMPDIR="$d" SOT_INSTALL_REPO=o/r ${envs[@]+"${envs[@]}"} \
        bash "$ENTRY_SRC/scripts/install.sh" "$@" 2>&1)" || ENTRY_RC=$?
}
verdicts() { printf '%s\n' "$ENTRY_OUT" | grep -c -E '^(PASS|FAIL|ONE STEP LEFT): ' || true; }
last() { printf '%s\n' "$ENTRY_OUT" | grep -v '^[[:space:]]*$' | tail -1; }
logged() { grep -c -F -- "$2" "$1/net.log" || true; }
record() {  # <d> <version>: an install at the default prefix that records <version>
    mkdir -p "$1/home/.local/share/sot"
    printf '{\n  "schema": 1,\n  "version": "%s"\n}\n' "$2" > "$1/home/.local/share/sot/install.json"
}

# The real sotd (SOT_TEST_SOTD) as a pack's, for the cases that need sotd install itself: REAL_SKIP says why not.
REAL_SOTD="${SOT_TEST_SOTD:-${CARGO_TARGET_DIR:-$ENTRY_SRC/rust/target}/debug/sotd}"
real_help="$("$REAL_SOTD" install --help 2>/dev/null)" || real_help=""
REAL_SKIP=""
if [ ! -x "$REAL_SOTD" ] || [ "${real_help#*Usage: sotd install}" = "$real_help" ]; then
    REAL_SKIP="no sotd with install at $REAL_SOTD"
elif ! command -v jq >/dev/null 2>&1; then
    REAL_SKIP="no jq on this host, which sotd install requires before its gates"
else
    line="$("$REAL_SOTD" --version)"; rv="$(printf '%s\n' "$line" | cut -d' ' -f2)"; rsha="$(printf '%s\n' "$line" | sed -E 's/^[^(]*\(([0-9a-f]+).*/\1/')"
    rcommit="$(git -C "$ENTRY_SRC" rev-parse "$rsha" 2>/dev/null)" || rcommit=""
    [ -n "$rcommit" ] || REAL_SKIP="its commit $rsha is not in this tree"
    JQ_TOOLS="$WORK/entry-jq"; mk_tools "$JQ_TOOLS" jq
fi
real_skip() {  # <what>: true, saying so, when the real sotd cannot run here
    [ -n "$REAL_SKIP" ] || return 1
    printf '    SKIP %s (%s)\n' "$1" "$REAL_SKIP"
}
real_pack() {  # <d>: a pack whose sotd is the real one, with a sot that says the same build
    local top="sot-$rv-$TGT"
    mkdir -p "$1/pack/$top"; cp "$REAL_SOTD" "$1/pack/$top/sotd"
    printf '#!/bin/sh\necho "sot %s (%s 2026-01-01, protocol 3)"\n' "$rv" "$rsha" > "$1/pack/$top/sot"; chmod +x "$1/pack/$top/sot"
    printf 'archive\n' > "$1/pack/$top.tar.gz"; printf '%s\n' "$rcommit" > "$1/pack/COMMIT"
    ( cd "$1/pack" && sha256_of "$top.tar.gz" COMMIT > SHA256SUMS )
}
# An install a daemon host left on the shared home: its record, binaries and a pointer armed over it.
shared_install() {  # <d>
    local p="$1/home/.local/share/sot"
    mkdir -p "$p/bin" "$p/updates" "$1/home/.config/sot" "$1/run"; chmod 700 "$1/run"
    printf '{\n  "schema": 1,\n  "version": "0.0.1",\n  "daemon": true,\n  "service": "systemd"\n}\n' > "$p/install.json"
    printf 'daemon host sotd\n' > "$p/bin/sotd"; printf '{"tag": "v9"}\n' > "$p/updates/pending-$TGT.json"
    printf 'hub = "hub-box"\n[host.hub-box]\ndaemon = true\n' > "$1/home/.config/sot/hosts.toml"
}
sotd_install() {  # <d> <PATH> <args...>: sotd install run as the bootstrap runs it
    local d="$1" path="$2"; shift 2
    ENTRY_RC=0
    ENTRY_OUT="$(env -i HOME="$d/home" PATH="$path" XDG_RUNTIME_DIR="$d/run" SOT_SELF_HOST=laptop "$d/pack/sot-$rv-$TGT/sotd" install --pack "$d/pack" "$@" 2>&1)" || ENTRY_RC=$?
}

# ---------------------------------------------------------------------------
case_start "entry_runs_the_tags_own_installer"
d="$WORK/e-channel"; entry_fixture "$d"; printf 'v2.0.0\n' > "$d/rel/latest"; printf 'v2.1.0-rc1\n' > "$d/rel/newest"
entry_run "$d" --local
check "no install: the channel is the latest stable release, run as an implicit run with the same arguments" "1 0 1" \
    "$(logged "$d" 'tag-installer v2.0.0 1 --local') $ENTRY_RC $(verdicts)"
record "$d" 1.9.0-rc2; : > "$d/net.log"; entry_run "$d"
check "a pre-release: the newest published release of any kind" "1" "$(logged "$d" 'tag-installer v2.1.0-rc1 1')"
record "$d" 2.0.1-dev+abc123; : > "$d/net.log"; entry_run "$d"
check "a build of the line: the newest published release too (its own sotd install says which way that moves it)" "1" "$(logged "$d" 'tag-installer v2.1.0-rc1 1')"
: > "$d/net.log"; entry_run "$d" --version v1.5.0 --be-only
check "a named version: that tag's installer, told it was named" "1 0" "$(logged "$d" 'tag-installer v1.5.0 0 --version v1.5.0 --be-only') $(logged "$d" 'api.github.com')"
check "every curl call carries the connect and stall bound" "0" \
    "$(grep '^curl ' "$d/net.log" | grep -vc -e '--connect-timeout 15 --speed-limit 1000 --speed-time 60' || true)"

# ---------------------------------------------------------------------------
# The newest release a pre-release install follows is the first published entry of the listing, and a refused listing
# never fails the run: it is asked again without the token, and then replaced by the latest stable release.
case_start "entry_takes_the_newest_published_release"
d="$WORK/e-list"; entry_fixture "$d"; printf 'v2.0.0\n' > "$d/rel/latest"; record "$d" 1.9.0-rc2
cat > "$d/rel/api-body" <<'JSON'
[
  {
    "url": "https://api.github.com/repos/o/r/releases/3",
    "author": {"login": "someone", "type": "User"},
    "tag_name": "v2.2.0-rc1",
    "target_commitish": "main",
    "name": "a title with \"tag_name\": \"v9.9.9\" in it",
    "draft": true,
    "prerelease": true,
    "assets": []
  },
  {
    "url": "https://api.github.com/repos/o/r/releases/2",
    "author": {"login": "someone", "type": "User"},
    "tag_name": "v2.1.0-rc1",
    "target_commitish": "main",
    "name": "v2.1.0-rc1",
    "draft": false,
    "prerelease": true,
    "assets": [{"name": "SHA256SUMS", "uploader": {"login": "someone"}}]
  },
  {
    "url": "https://api.github.com/repos/o/r/releases/1",
    "tag_name": "v2.0.0",
    "draft": false,
    "prerelease": false
  }
]
JSON
entry_run "$d"
check "the first listed entry is a draft: the first published one is taken, and a draft's tag is never fetched" "1 0 0 1" \
    "$(logged "$d" 'tag-installer v2.1.0-rc1 1') $(logged "$d" 'v2.2.0-rc1/') $ENTRY_RC $(verdicts)"
printf '[{"tag_name": "v2.2.0-rc1", "draft": true}, {"tag_name": "v2.1.9-rc1", "draft": true}]' > "$d/rel/api-body"; : > "$d/net.log"
entry_run "$d"
check "a listing of drafts only is no newest release: the latest stable release is taken and the line says so" "1 0 1 1" \
    "$(logged "$d" 'tag-installer v2.0.0 1') $ENTRY_RC $(verdicts) $(printf '%s\n' "$ENTRY_OUT" | grep -c 'taking its latest stable release v2.0.0' || true)"
rm -f "$d/rel/api-body"; printf 'v2.1.0-rc1\n' > "$d/rel/newest"; : > "$d/net.log"
echo 401 > "$d/rel/api-code-token"
entry_run "$d" GITHUB_TOKEN=tok-test
check "a token GitHub refuses: the listing is asked again without it and answers (one call with the header, one without)" "1 2 1 0 1" \
    "$(logged "$d" 'tag-installer v2.1.0-rc1 1') $(logged "$d" 'api.github.com') $(logged "$d" 'Authorization: Bearer tok-test') $ENTRY_RC $(verdicts)"
check "and it says nothing of a latest stable release it did not take" "0" "$(printf '%s\n' "$ENTRY_OUT" | grep -c 'latest stable' || true)"
echo 403 > "$d/rel/api-code"; : > "$d/net.log"
entry_run "$d" GITHUB_TOKEN=tok-test
check "a listing refused with the token and without: the latest stable release, run as an implicit run" "1 2 0 1" \
    "$(logged "$d" 'tag-installer v2.0.0 1') $(logged "$d" 'api.github.com') $ENTRY_RC $(verdicts)"
check "the one line says that and why" "The release listing of o/r failed (HTTP 403); taking its latest stable release v2.0.0, not the newest of any kind" \
    "$(printf '%s\n' "$ENTRY_OUT" | grep 'latest stable')"
check "every curl call of that run carries the connect and stall bound" "0" \
    "$(grep '^curl ' "$d/net.log" | grep -vc -e '--connect-timeout 15 --speed-limit 1000 --speed-time 60' || true)"
: > "$d/net.log"; entry_run "$d"
check "with no token set the listing is asked once, and the fallback is the same" "1 1 0" \
    "$(logged "$d" 'tag-installer v2.0.0 1') $(logged "$d" 'api.github.com') $ENTRY_RC"
printf '#!/bin/sh\ncase "$*" in *api.github.com*) printf "\\n000"; exit 6 ;; *) exit 6 ;; esac\n' > "$d/stubs/curl"; chmod +x "$d/stubs/curl"
entry_run "$d"
check "the listing and the latest release both unreachable: one FAIL naming the target step" "1 1 FAIL: target: could not list the releases of o/r (no answer) or resolve its latest release; retry later, or name the release with --version <tag>, which needs no listing" \
    "$ENTRY_RC $(verdicts) $(last)"
# The refusal that never moves an install backwards decides as it always does: the real sotd as the pack of the latest
# stable release, an install newer than it, nothing written.
if ! real_skip "a refused listing with a stable release older than the install"; then
    d="$WORK/e-list-back"; entry_fixture "$d"; printf 'v%s\n' "$rv" > "$d/rel/latest"; : > "$d/rel/real-installer"; echo 403 > "$d/rel/api-code"
    top="sot-$rv-$TGT"; r="$d/rel/v$rv"; mkdir -p "$r/x/$top"; cp "$REAL_SOTD" "$r/x/$top/sotd"
    printf '#!/bin/sh\necho "sot %s (%s 2026-01-01, protocol 3)"\n' "$rv" "$rsha" > "$r/x/$top/sot"; chmod +x "$r/x/$top/sot"
    tar -cf - -C "$r/x" "$top" | gzip -1 > "$r/$top.tar.gz"; rm -rf "${r:?}/x"
    printf '%s\n' "$rcommit" > "$r/COMMIT"; ( cd "$r" && sha256_of "$top.tar.gz" COMMIT > SHA256SUMS )
    record "$d" 9.0.0-rc1; before="$(tree_of "$d/home")"
    entry_run "$d" PATH="$d/stubs:$ENTRY_TOOLS:$JQ_TOOLS" --be-only --no-service
    check "a stable release older than the install: refused as a direction (exit 2, one verdict)" "2 1 FAIL: direction" \
        "$ENTRY_RC $(verdicts) $(last | cut -c1-15)"
    check "after the line that says which release was taken" "1" "$(printf '%s\n' "$ENTRY_OUT" | grep -c "taking its latest stable release v$rv" || true)"
    check "nothing under the home changed" "$before" "$(tree_of "$d/home")"
fi

# ---------------------------------------------------------------------------
case_start "entry_checks_the_pack_before_anything_of_it_runs"
d="$WORK/e-pack"; entry_fixture "$d"; entry_pack "$d" v3.0.0
entry_run "$d" SOT_INSTALL_TAG=v3.0.0 --be-only
check "a bootstrap tag selects the checked pack and forwards only the person's arguments to sotd install" "0 1" \
    "$ENTRY_RC $(grep -c 'sotd install --pack .* --be-only \[' "$d/net.log" || true)"
check "the pack it ran from holds SHA256SUMS, the archive, COMMIT and the unpacked folder" "[COMMIT SHA256SUMS sot-3.0.0-$TGT sot-3.0.0-$TGT.tar.gz ]" \
    "$(sed -n 's/^sotd install.*\(\[.*\]\)$/\1/p' "$d/net.log" | head -1)"
check "its scratch is gone" "0" "$(find "$d" -maxdepth 1 -name 'sot-install.*' | wc -l | tr -d ' ')"
mkdir -p "$d/arch"; cp "$d/rel/v3.0.0/"*.tar.gz "$d/rel/v3.0.0/COMMIT" "$d/rel/v3.0.0/SHA256SUMS" "$d/arch/"
: > "$d/net.log"; entry_run "$d" --archive "$d/arch" --be-only
check "--archive runs this bootstrap with the folder's pack and fetches nothing" "0 1 0" "$ENTRY_RC $(logged "$d" 'sotd install --pack') $(grep -c '^curl ' "$d/net.log" || true)"
printf 'tampered\n' >> "$d/arch/sot-3.0.0-$TGT.tar.gz"; : > "$d/net.log"; entry_run "$d" --archive "$d/arch"
check "an archive that does not match SHA256SUMS: FAIL before its sotd runs" "1 0 1" "$ENTRY_RC $(logged "$d" 'sotd install') $(verdicts)"
check "the line names the check" "FAIL: verify: checksum verification FAILED" "$(last)"
cp "$d/rel/v3.0.0/"*.tar.gz "$d/arch/"; ( cd "$d/arch" && sha256_of "sot-3.0.0-$TGT.tar.gz" > SHA256SUMS ); entry_run "$d" --archive "$d/arch"
check "a COMMIT SHA256SUMS does not list is refused" "FAIL: verify: COMMIT is not listed in SHA256SUMS; every file of the pack must be checksummed" "$(last)"
( cd "$d/arch" && sha256_of "sot-3.0.0-$TGT.tar.gz" COMMIT > SHA256SUMS; printf 'x\n' > LIBC ); entry_run "$d" --archive "$d/arch"
check "a LIBC SHA256SUMS does not list is refused" "FAIL: verify: LIBC is not listed in SHA256SUMS; every file of the pack must be checksummed" "$(last)"
v=0.6.7-dev+7a64a6060; entry_pack "$d" "v$v"; rm -rf "$d/arch"; mkdir -p "$d/arch"; cp "$d/rel/v$v/"*.tar.gz "$d/rel/v$v/COMMIT" "$d/rel/v$v/SHA256SUMS" "$d/arch/"
entry_run "$d" --archive "$d/arch"
check "a version with a + is a name, not a pattern" "0" "$ENTRY_RC"
entry_pack "$d" v3.0.1 norun; entry_run "$d" SOT_INSTALL_TAG=v3.0.1
check "an unpacked sotd that cannot run: its own error, then one FAIL" "1 1 1" "$ENTRY_RC $(printf '%s\n' "$ENTRY_OUT" | grep -c 'GLIBC_2.99 not found' || true) $(verdicts)"
entry_pack "$d" v3.0.2 old; entry_run "$d" SOT_INSTALL_TAG=v3.0.2
check "a release whose sotd has no install is installed only by its own installer" "1" "$(printf '%s\n' "$ENTRY_OUT" | grep -c 'release 3.0.2 predates sotd install' || true)"
# sotd install asks the version of each binary its role starts: a backend-only run never starts the window, so a
# frontend that cannot run on this host's libc does not stop it before its gates (here the shared-install refusal).
if ! real_skip "a --be-only run whose frontend cannot start here"; then
    d="$WORK/e-pack-be"; mkdir -p "$d"; real_pack "$d"; shared_install "$d"
    printf '#!/bin/sh\necho "sot: GLIBC_2.35 not found" >&2\nexit 1\n' > "$d/pack/sot-$rv-$TGT/sot"
    sotd_install "$d" "$JQ_TOOLS" --be-only --no-service
    check "a --be-only run whose frontend cannot start here goes on to its gates" "2 1" \
        "$ENTRY_RC $(printf '%s\n' "$ENTRY_OUT" | grep -c 'FAIL: gate: hosts.toml runs no sotd on this host' || true)"
fi

# ---------------------------------------------------------------------------
# The server a run names goes into the launcher and ssh's arguments: a name outside the one grammar (topology's
# is_plain_host_name) is refused by the bootstrap before it fetches anything, whatever release it would have run, and by
# sotd install itself with nothing under the home.
case_start "entry_refuses_a_server_name_that_is_no_plain_host_name"
BAD_NAMES=('$(touch F)' 'x"; touch F; "' '-oProxyCommand=x' "a'b" 'a"b' 'a`touch F`' 'a;touch F' 'a b' $'a\nb' $'srv\n' 'me@srv' 'MyServer')
d="$WORK/e-alias"; entry_fixture "$d"; printf 'v2.0.0\n' > "$d/rel/latest"
for opt in --backend --hub; do
    bad=0
    for name in "${BAD_NAMES[@]}"; do
        entry_run "$d" "$opt" "$name"
        [ "$ENTRY_RC $(verdicts)" = "2 1" ] || { bad=$((bad + 1)); printf '      %s %q: exit %s: %s\n' "$opt" "$name" "$ENTRY_RC" "$(last)"; }
        starts_with "$opt $(printf %q "$name"): the last line is the refusal" "FAIL: options: $opt" "$(last)"
    done
    check "$opt: every such name is one refusal, exit 2" "0" "$bad"
done
check "and nothing was fetched or run for any of them" "0 no" "$(grep -c . "$d/net.log" || true) $([ -e "$d/home/F" ] || [ -e F ] && echo yes || echo no)"
entry_run "$d" --backend my-server_2.lab
check "a plain name goes on to the release's installer" "0 1" "$ENTRY_RC $(logged "$d" 'tag-installer v2.0.0 1 --backend my-server_2.lab')"
if ! real_skip "the real sotd's refusal of such a name"; then
    d="$WORK/e-alias-real"; mkdir -p "$d/home"; real_pack "$d"; before="$(tree_of "$d/home")"; bad=0
    for name in "${BAD_NAMES[@]}"; do
        sotd_install "$d" "$JQ_TOOLS" --backend "$name"
        [ "$ENTRY_RC $(verdicts)" = "2 1" ] || { bad=$((bad + 1)); printf '      %q: exit %s: %s\n' "$name" "$ENTRY_RC" "$(last)"; }
    done
    check "sotd install refuses each itself, and nothing under the home changed" "0 $before" "$bad $(tree_of "$d/home")"
    # An older install wrote such a name into its launcher: an update that names no role reads it back and refuses it.
    mkdir -p "$d/home/.local/share/sot" "$d/home/.local/bin"
    printf '{\n  "schema": 1,\n  "version": "0.0.1",\n  "daemon": false,\n  "frontend": true\n}\n' > "$d/home/.local/share/sot/install.json"
    printf 'export SOT_HOST="$(touch F)"\nexport SOT_FRONTEND_BIN="%s/home/.local/share/sot/bin/sot"\n' "$d" > "$d/home/.local/bin/sot-launch"
    before="$(tree_of "$d/home")"; sotd_install "$d" "$JQ_TOOLS" --archive "$d/pack"
    check "a recorded one is refused too, and nothing changed" "2 1 $before" "$ENTRY_RC $(verdicts) $(tree_of "$d/home")"
    # The name ssh knows the server by is the one just refused: the way on is another name for it, from a Host entry.
    check "the last line names the Host entry that gives the server a name to use, and the option that takes it" "1 0" \
        "$(last | grep -c 'FAIL: role: .*Host.*~/.ssh/config.*--backend' || true) $(last | grep -c 'the name ssh knows the server by' || true)"
fi

# ---------------------------------------------------------------------------
# --hub fetches the group's file through ssh (a stand-in that knows the hub as srv, and any other name as no computer). A
# first copy is taken only under the name the file gives its hub, and the last line, which an agent reports, says so.
case_start "entry_says_why_a_hub_was_refused"
if ! real_skip "a --hub that is not the name the file gives its hub"; then
    d="$WORK/e-hub"; mkdir -p "$d/home" "$d/stubs"; real_pack "$d"
    cat > "$d/stubs/ssh" <<'SSH'
#!/bin/sh
while :; do case "$1" in -o) shift 2 ;; -*) shift ;; *) break ;; esac; done
[ "$1" = srv ] || { printf 'a banner of two lines\nssh: Could not resolve hostname %s\n' "$1" >&2; exit 255; }
printf 'hub = "labbox"\n[host.labbox]\ndaemon = true\n[host.laptop]\nfrontend = true\n'
SSH
    chmod +x "$d/stubs/ssh"; before="$(tree_of "$d/home")"
    sotd_install "$d" "$d/stubs:$JQ_TOOLS" --hub srv
    check "one refusal, and nothing under the home changed" "1 1 $before" "$ENTRY_RC $(verdicts) $(tree_of "$d/home")"
    check "it names the hub, the Host entry and the run that takes the file" "1" \
        "$(last | grep -c 'FAIL: role: .*srv.*names its hub .labbox.*Host labbox.*run it again with --hub labbox' || true)"
fi

# ---------------------------------------------------------------------------
case_start "entry_ends_every_exit_in_one_verdict_line"
d="$WORK/e-verdict"; entry_fixture "$d"; entry_pack "$d" v3.0.0
entry_run "$d" --version
check "an option with no value: one FAIL, exit 2" "2 1 FAIL: options: --version needs a value" "$ENTRY_RC $(verdicts) $(last)"
entry_run "$d" SOT_INSTALL_TAG=v3.0.0 STUB_LINE="FAIL: gate: refused" STUB_RC=2
check "sotd install's refusal is the run's one line and its exit code" "2 1 FAIL: gate: refused" "$ENTRY_RC $(verdicts) $(last)"
entry_run "$d" SOT_INSTALL_TAG=v3.0.0 STUB_LINE="partial output" STUB_RC=9
check "a sotd install that ends with no verdict is named" "1 1 FAIL: install: sotd install ended with exit 9 and no verdict" "$ENTRY_RC $(verdicts) $(last)"
entry_run "$d" SOT_INSTALL_TAG=v9.9.9
check "a release with no assets: one FAIL" "1 1" "$ENTRY_RC $(verdicts)"
printf '#!/bin/sh\nexit 6\n' > "$d/stubs/curl"; chmod +x "$d/stubs/curl"
entry_run "$d"
check "an unreachable network: one FAIL naming the target step" "1 1" "$ENTRY_RC $(verdicts)"
check "the line says what it could not do" "FAIL: target: could not resolve the latest release of o/r" "$(last)"
# A TERM sent to the bootstrap alone, while sotd install runs: it is passed on, so the install stops and prints the one
# verdict, and the run ends by the signal with its scratch gone.
d="$WORK/e-signal"; entry_fixture "$d"; entry_pack "$d" v3.0.3 slow
env -i HOME="$d/home" PATH="$d/stubs:$ENTRY_TOOLS" TMPDIR="$d" SOT_INSTALL_REPO=o/r SOT_INSTALL_TAG=v3.0.3 \
    bash "$ENTRY_SRC/scripts/install.sh" --be-only > "$d/sig.out" 2>&1 &
sig_pid=$!; t0=$SECONDS
n=0; while [ "$n" -lt 150 ] && ! grep -q '^sotd install' "$d/net.log"; do sleep 0.1; n=$((n + 1)); done
kill -TERM "$sig_pid"
sig_rc=0; wait "$sig_pid" || sig_rc=$?
check "a TERM to the bootstrap mid-install ends the run by the signal (143), well before the install would end" "143 yes" \
    "$sig_rc $([ $((SECONDS - t0)) -lt 20 ] && echo yes || echo no)"
check "sotd install got it, and its verdict is the one line, the last" "1 1 FAIL: comm: stopped" \
    "$(logged "$d" 'sotd got TERM') $(grep -c -E '^(PASS|FAIL|ONE STEP LEFT): ' "$d/sig.out" || true) $(tail -1 "$d/sig.out")"
check "its scratch is gone" "0" "$(find "$d" -maxdepth 1 -name 'sot-install.*' | wc -l | tr -d ' ')"
# A TERM to sotd install while a step runs (here the checkout's clone, which starts two children: one that ends on TERM
# and one that ignores it): the step and what it started end before the verdict, the second after the grace, and the
# verdict is the one line and the last; nothing the step started writes after it.
if ! real_skip "a TERM to sotd install mid-step"; then
    d="$WORK/e-term"; mkdir -p "$d/stubs" "$d/ctl" "$d/run"; chmod 700 "$d/run"; real_pack "$d"
    cat > "$d/stubs/git" <<GIT
#!/bin/sh
case " \$* " in
    *" clone "*)
        sh -c 'sleep 3; echo late >> "$d/ctl/late"' &
        sh -c 'trap "" TERM; sleep 14; echo late >> "$d/ctl/late"' &
        echo cloning >> "$d/ctl/log"; sleep 30 ;;
esac
exec "$(type -P git)" "\$@"
GIT
    chmod +x "$d/stubs/git"
    env -i HOME="$d/home" PATH="$d/stubs:$JQ_TOOLS" XDG_RUNTIME_DIR="$d/run" SOT_SELF_HOST=laptop SOT_INSTALL_ORIGIN="$ENTRY_SRC" \
        "$d/pack/sot-$rv-$TGT/sotd" install --pack "$d/pack" --be-only --no-service > "$d/term.out" 2>&1 &
    term_pid=$!
    n=0; while [ "$n" -lt 300 ] && [ ! -s "$d/ctl/log" ]; do sleep 0.1; n=$((n + 1)); done
    t0=$SECONDS; kill -TERM "$term_pid"
    term_rc=0; wait "$term_pid" || term_rc=$?
    # Past the time either child would have written.
    while [ $((SECONDS - t0)) -lt 16 ]; do sleep 1; done
    check "a TERM to sotd install mid-step ends it by the signal (143), with one verdict, the last" "143 1 FAIL: layout: stopped" \
        "$term_rc $(grep -c -E '^(PASS|FAIL|ONE STEP LEFT): ' "$d/term.out" || true) $(tail -1 "$d/term.out")"
    check "and nothing the step started wrote after the verdict" "no" "$([ -e "$d/ctl/late" ] && echo wrote || echo no)"
fi

# ---------------------------------------------------------------------------
# The real sotd as the pack's: a refused install changes nothing under the home (the prefix, ~/.local, the comm home).
case_start "entry_refuses_without_writing"
if ! real_skip "the real sotd refusals"; then
    d="$WORK/e-refuse-host"; mkdir -p "$d"; real_pack "$d"; shared_install "$d"; before="$(tree_of "$d/home")"
    sotd_install "$d" "$JQ_TOOLS" --be-only --no-service
    check "a host hosts.toml runs no sotd on is refused over the shared install (exit 2, one verdict)" "2 1" "$ENTRY_RC $(verdicts)"
    check "it says why" "1" "$(printf '%s\n' "$ENTRY_OUT" | grep -c 'FAIL: gate: hosts.toml runs no sotd on this host, and .* already holds an install' || true)"
    check "nothing under the home changed" "$before" "$(tree_of "$d/home")"
    d="$WORK/e-refuse-jq"; mkdir -p "$d"; real_pack "$d"; shared_install "$d"; before="$(tree_of "$d/home")"
    sotd_install "$d" "$ENTRY_TOOLS" --be-only --no-service
    check "an install without jq stops naming the command that installs it" "1 1" \
        "$ENTRY_RC $(printf '%s\n' "$ENTRY_OUT" | grep -c 'sot-comm needs jq, which is not on PATH: install it with ' || true)"
    check "nothing under the home changed" "$before" "$(tree_of "$d/home")"
    d="$WORK/e-refuse-flag"; mkdir -p "$d"; real_pack "$d"
    sotd_install "$d" "$JQ_TOOLS" --frob
    check "an unknown option: one FAIL, exit 2" "2 1 FAIL: options: unknown flag: --frob" "$ENTRY_RC $(verdicts) $(last)"
    sotd_install "$d" "$JQ_TOOLS" --prefix "$d/a b"
    check "a prefix with a space is refused before anything is written" "1 no" "$ENTRY_RC $([ -e "$d/a b" ] && echo yes || echo no)"
fi
