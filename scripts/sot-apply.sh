#!/bin/sh
# sot-apply — fast, OFFLINE apply of an armed pending update (ADR 0030 Phase
# C3). Consumes <prefix>/updates/pending-<target>.json (written by the stage
# → prepare → arm pipeline): re-verifies the staged tree (per-file digests
# from files.sha256, archive digest, prepared worktree commit + cleanliness),
# swaps binaries (keeping .prev), flips the repo/current symlink, rewrites
# install.json, records last-good + a just-applied health marker, clears the
# pointer, prunes old versions. All transaction state is namespaced by
# TARGET: a shared $HOME serves several platforms from one updates root.
#
# FAIL-OPEN BY CONTRACT: every problem leaves a working install and a
# "sot-apply:" log line. A verification failure BEFORE mutation leaves
# everything untouched and exits 0 (and clears a pointer whose stage is
# damaged, so the daemon re-stages instead of looping). A backup that cannot
# be written exits 1 before anything is replaced. A failure AFTER mutation
# restores the previous binaries and symlinks and exits 0. A rollback that
# cannot restore a binary exits 1 and leaves the record and links alone.
# Every caller ignores the status. `--drop-only` (the rendered wrapper's, after its own pre-check refused the pointer)
# exits after the in-lock refusal check, dropping a pointer that will not apply and applying nothing. Invoked by:
#   - sot-launch (all Unix roles) — which stops/restarts the daemon around it;
#   - systemd:  ExecStartPre=-<prefix>/bin/sot-apply, through bash -c with ~/.bashrc sourced (daemon already stopped);
#   - sotd's update.apply op (arms + exits; the restart path runs this).
#
# No network, no npm; Julia only for the comm refresh after an apply, which is fail-open. The rest happened at prepare
# time.
# Installed to <prefix>/bin/ by sotd install and shipped inside release
# archives; keep POSIX sh (macOS dash/bash).

set -u

log() { printf 'sot-apply: %s\n' "$*" >&2; }  # printf: a shell's echo turns the \n in a logged command into a newline

# Byte-identical to scripts/lib/sot-daemon.sh's (a test pins it): this script
# runs as an installed binary, and copies before it reads the library of the commit it applies.
sot_install_copy() {  # <src> <dst> [mode]
    if cp -p "$1" "$2.new.$$" && { [ -z "${3:-}" ] || chmod "$3" "$2.new.$$"; } && mv -f "$2.new.$$" "$2"; then
        return 0
    fi
    rm -f "${2:?}.new.$$"
    return 1
}

# Byte-identical to scripts/lib/sot-daemon.sh's (a test pins it).
sot_sed_literal() {  # <text>: the text as the replacement of an s|...|...| command, every byte literal
    printf '%s' "$1" | sed -e 's/[\\&|]/\\&/g'
}

# Byte-identical to scripts/lib/sot-daemon.sh's (a test pins it); the library comes from the commit being applied, so the
# check before the flip runs this copy.
sot_path_refused() {  # <what: prefix|home> <path>
    local ch= list='% \ '"'"' " $ ` & | ; space tab newline'
    case "$2" in
        *'%'*) ch='%' ;;
        *'\'*) ch='\' ;;
        *"'"*) ch="'" ;;
        *'"'*) ch='"' ;;
        *'$'*) ch='$' ;;
        *'`'*) ch='`' ;;
        *'&'*) ch='&' ;;
        *'|'*) ch='|' ;;
        *';'*) ch=';' ;;
        *' '*) ch=space ;;
        *'	'*) ch=tab ;;
        *'
'*) ch=newline ;;
        *) return 1 ;;
    esac
    printf 'ERROR: the %s %s holds %s, which a unit, launcher or shell line would read as syntax; use a %s with none of: %s\n' "$1" "$2" "$ch" "$1" "$list" >&2
    return 0
}

# Prefix = parent of this script's bin dir. A staged copy the installed apply re-executed (below, with
# SOT_APPLY_REEXECED set) lies under <prefix>/updates/<tag>-<target>/<top>/, which names the prefix: the installed apply
# builds that path itself, and every installed apply since v0.6.5 sets the same variable, so one rule serves them all.
SELF="$0"
case "$SELF" in */*) ;; *) SELF="$(command -v -- "$0" || echo "$0")";; esac
BIN_DIR="$(cd "$(dirname -- "$SELF")" && pwd)"
PREFIX="$(dirname -- "$BIN_DIR")"
if [ -n "${SOT_APPLY_REEXECED:-}" ]; then
    STAGE_UP="$(dirname -- "$(dirname -- "$BIN_DIR")")"
    [ "$(basename -- "$STAGE_UP")" != updates ] || PREFIX="$(dirname -- "$STAGE_UP")"
fi
UPDATES="$PREFIX/updates"

# ---- host target (never trust the pointer's word for what THIS box is) ------
case "$(uname -s)-$(uname -m)" in
    Linux-x86_64)  TARGET=linux-x86_64 ;;
    Darwin-arm64)  TARGET=macos-aarch64 ;;
    *) log "platform $(uname -s)-$(uname -m) not in the release matrix — nothing to apply"; exit 0 ;;
esac

PENDING="$UPDATES/pending-$TARGET.json"
LASTGOOD="$UPDATES/last-good-$TARGET.json"
MARKER="$UPDATES/just-applied-$TARGET"
UNIT_BAK="$UPDATES/sotd.service.prev-$TARGET"
WRAP_BAK="$UPDATES/sot-launch.prev-$TARGET"

# ---- a pointer that no longer fits this install ------------------------------
# The installed sotd answers (it holds the version comparison, so there is no second semver in shell): `update
# pointer` exits 3 for a pointer armed over an install that is no longer this one, or sitting at or below this
# install's version, and prints why. Any other answer (0; 1 or 2 from a sotd that predates the verb; 126 or 127 for no
# sotd at all) leaves the checks below to decide, as before. Asked ABOVE the re-exec that follows, so a pointer's own
# release's script is never handed a pointer the installed one would refuse; the drop itself waits for the lock.
ptr_refusal() {
    [ -x "$PREFIX/bin/sotd" ] || return 1
    PTR_WHY="$("$PREFIX/bin/sotd" update pointer --prefix "$PREFIX" --target "$TARGET" 2>/dev/null)"
    [ $? -eq 3 ]
}

# ---- prefer a STAGED release's OWN sot-apply, once -------------------------
# Finding 1b (v0.6.5 macOS field report): the INSTALLED copy of this
# script (the one actually running right now) can predate fixes a newer
# release's own copy carries -- it is the same problem finding 1a's daemon
# check guards against, one level up. When a pending update has already
# staged a newer sot-apply, hand off to it instead of running our own,
# older logic. This must happen BEFORE the staging lock below is taken:
# `exec` replaces this whole process image, so the EXIT trap that would
# release the lock never runs, and the staged copy re-entering its own
# lock section would just find the dir already there and refuse ("staging
# lock held"). SOT_APPLY_REEXECED stops this from ever looping (the
# staged copy sees it set and skips straight past this block), and
# the staged copy's place under <prefix>/updates/ tells it which install it applies onto.
# `--drop-only` never re-executes: the release's own copy may not know it.
#
# Only helps FUTURE upgrades: an old box's old apply predates this guard
# too, so it can never reach it -- finding 1a's daemon-side sibling check
# is what protects an upgrade already in the past.
if [ -z "${SOT_APPLY_REEXECED:-}" ] && [ "${1:-}" != --drop-only ] && [ -f "$PENDING" ] && ! ptr_refusal; then
    stage_field() { sed -n 's/^ *"'"$1"'": *"\([^"]*\)".*/\1/p' "$PENDING" | sed -n 1p; }
    STAGE_TAG="$(stage_field tag)"
    STAGE_ASSET="$(stage_field asset)"
    if [ -n "$STAGE_TAG" ] && [ -n "$STAGE_ASSET" ]; then
        STAGE_TOP="${STAGE_ASSET%.tar.gz}"; STAGE_TOP="${STAGE_TOP%.zip}"
        STAGE_APPLY="$UPDATES/$STAGE_TAG-$TARGET/$STAGE_TOP/sot-apply"
        if [ -x "$STAGE_APPLY" ]; then
            log "re-executing the staged sot-apply ($STAGE_APPLY)"
            SOT_APPLY_REEXECED=1 exec "$STAGE_APPLY" "$@"
        fi
    fi
fi


sha_file() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" 2>/dev/null | cut -d' ' -f1
    elif command -v shasum >/dev/null 2>&1; then
        shasum -a 256 "$1" 2>/dev/null | cut -d' ' -f1
    fi
}

# Everything below (rollback included) runs under the staging lock shared
# with the Rust updater — arm/apply/rollback are one critical section.
LOCK="$UPDATES/.lock"
[ -d "$UPDATES" ] || exit 0
if ! mkdir "$LOCK" 2>/dev/null; then
    log "staging lock held — skipping this launch"
    exit 0
fi
printf '%s@%s#sh\n' "$$" "$(hostname 2>/dev/null || echo unknown)" > "$LOCK/owner" 2>/dev/null || true
cleanup() { rm -f "${LOCK:?}/owner" "${LOCK:?}/head-error" 2>/dev/null; rmdir "$LOCK" 2>/dev/null; }
trap cleanup EXIT INT TERM

# Put back the unit and wrapper the latest apply backed up. A backup exists
# only when that apply owned and re-rendered the file, so no second ownership
# check is needed. Failures only log: rollback goes on.
restore_rendered() {
    UNIT_FILE="$HOME/.config/systemd/user/sotd.service"
    WRAP_FILE="$HOME/.local/bin/sot-launch"
    if [ -f "$UNIT_BAK" ]; then
        if sot_install_copy "$UNIT_BAK" "$UNIT_FILE"; then
            log "restored $UNIT_FILE"
        else
            log "could not restore $UNIT_FILE (backup kept at $UNIT_BAK)"
        fi
        if command -v systemctl >/dev/null 2>&1; then
            timeout 10 systemctl --user daemon-reload >/dev/null 2>&1 \
                || log "systemctl --user daemon-reload failed (the unit file is restored)"
        fi
    fi
    if [ -f "$WRAP_BAK" ]; then
        if sot_install_copy "$WRAP_BAK" "$WRAP_FILE"; then
            log "restored $WRAP_FILE"
        else
            log "could not restore $WRAP_FILE (backup kept at $WRAP_BAK)"
        fi
    fi
}

# ---- rollback mode -----------------------------------------------------------
# sot-apply --rollback: restore the last-good transaction after a crash-loop
# (invoked by sot-launch's supervisor, gated there on a FRESH just-applied
# marker). Restores .prev binaries, flips repo/current back, marks the failed
# version bad so it is never re-armed, rewrites install.json.
if [ "${1:-}" = "--rollback" ]; then
    [ -f "$LASTGOOD" ] || { log "rollback requested but no last-good state — nothing to do"; exit 0; }
    lgfield() { sed -n 's/^ *"'"$1"'": *"\([^"]*\)".*/\1/p' "$LASTGOOD" | sed -n 1p; }
    LG_TAG="$(lgfield tag)"
    LG_CHECKOUT="$(lgfield checkout)"
    BAD_TAG="$(sed -n 's/^ *"tag": *"\([^"]*\)".*/\1/p' "$PREFIX/install.json" 2>/dev/null | sed -n 1p)"
    [ -n "$LG_CHECKOUT" ] && [ -d "$LG_CHECKOUT" ] || {
        log "last-good checkout '$LG_CHECKOUT' missing — cannot roll back"; exit 0; }
    if [ "$BAD_TAG" = "$LG_TAG" ]; then
        log "install already at last-good $LG_TAG — nothing to roll back"; exit 0
    fi
    log "ROLLING BACK to $LG_TAG (marking $BAD_TAG bad for $TARGET)"
    # A program that does not name the REPL lane the installed sotd names (a release older than the REPL hosts fails
    # the question) cannot reach the hosts the release in place started, so a row would get a second Julia: the
    # installed sotd ends them first. Each call is bounded where `timeout` exists (macOS has none).
    if [ -f "$PREFIX/bin/sotd.prev" ]; then
        bound=""; ! command -v timeout >/dev/null 2>&1 || bound="timeout 30"
        lane="$($bound "$PREFIX/bin/sotd" repl-host --protocol 2>/dev/null)"
        if [ -n "$lane" ] && [ "$($bound "$PREFIX/bin/sotd.prev" repl-host --protocol 2>/dev/null)" != "$lane" ]; then
            $bound "$PREFIX/bin/sotd" repl-host end-all >&2 || log "WARNING: not every REPL host was ended; a row may start a second Julia"
        fi
    fi
    # A binary that cannot be restored fails the rollback before the links
    # or the record move, so they never name last-good beside a bad binary.
    for b in sot sotd sot-capsule sot-webview sot-apply; do
        [ -f "$PREFIX/bin/$b.prev" ] || continue
        sot_install_copy "$PREFIX/bin/$b.prev" "$PREFIX/bin/$b" || {
            log "ERROR: rollback could not restore $PREFIX/bin/$b from $PREFIX/bin/$b.prev; install.json and repo/current are unchanged"
            exit 1
        }
    done
    ln -sfn "$LG_CHECKOUT" "$PREFIX/repo/current"
    ln -sfn "$LG_CHECKOUT" "$PREFIX/julia/current" 2>/dev/null
    restore_rendered
    case "$BAD_TAG" in
        v[0-9]*) : > "$UPDATES/bad-$BAD_TAG-$TARGET" ;;
    esac
    if [ -f "$PREFIX/install.json" ] && [ -n "$LG_TAG" ]; then
        sed -e 's|"version": *"[^"]*"|"version": "'"$(sot_sed_literal "${LG_TAG#v}")"'"|' \
            -e 's|"tag": *"[^"]*"|"tag": "'"$(sot_sed_literal "$LG_TAG")"'"|' \
            "$PREFIX/install.json" > "$PREFIX/install.json.tmp" \
            && mv -f "$PREFIX/install.json.tmp" "$PREFIX/install.json"
    fi
    rm -f "${PENDING:?}" "${MARKER:?}"
    log "rollback complete — running $LG_TAG"
    exit 0
fi

[ -f "$PENDING" ] || exit 0

# ---- parse the pointer (our own pretty-printed JSON: one key per line) -------
field() { sed -n 's/^ *"'"$1"'": *"\([^"]*\)".*/\1/p' "$PENDING" | sed -n 1p; }
TAG="$(field tag)"
PTR_TARGET="$(field target)"
CHECKOUT="$(field checkout)"
COMMIT="$(field commit)"
ASSET="$(field asset)"
ASSET_SHA="$(field asset_sha256)"

drop_pending() { rm -f "${PENDING:?}"; }

# Under the lock now: the pointer the question above refused goes. The installed sotd answers, whichever copy asks.
if ptr_refusal; then
    log "pending pointer will not apply (${PTR_WHY#refuse: }) — dropping"
    drop_pending
    exit 0
fi
# The wrapper's pre-check refused this pointer and left the daemon running; one that fits now, armed in between, waits
# for the next start, with the daemon stopped as usual.
[ "${1:-}" != --drop-only ] || exit 0

case "$TAG" in
    v[0-9]*) ;;
    *) log "pending tag '$TAG' fails validation — dropping pointer"; drop_pending; exit 0 ;;
esac
case "$TAG" in
    */*|*..*|*\\*) log "pending tag '$TAG' contains path material — dropping pointer"; drop_pending; exit 0 ;;
esac
[ "$PTR_TARGET" = "$TARGET" ] || {
    log "pending pointer is for target '$PTR_TARGET', this host is $TARGET — dropping"; drop_pending; exit 0; }
[ -n "$CHECKOUT" ] && [ -n "$COMMIT" ] && [ -n "$ASSET" ] && [ -n "$ASSET_SHA" ] || {
    log "pending pointer is missing fields — dropping"; drop_pending; exit 0; }

# A prefix or home the rendered unit and wrapper cannot carry is no update to apply: refused before the flip, with the
# pointer dropped, so a window launch never loops on a try-restart (the predicate's own line names the path and character).
if sot_path_refused prefix "$PREFIX" || sot_path_refused home "${HOME:-}"; then
    log "pending pointer will not apply (the prefix or home above) — dropping"
    drop_pending
    exit 0
fi

# Stage dirs are keyed <tag>-<target> (shared roots serve several platforms).
READY="$UPDATES/$TAG-$TARGET"
TOP="${ASSET%.tar.gz}"; TOP="${TOP%.zip}"
STAGED="$READY/$TOP"

# Already at this version? Clear the stale pointer and move on.
CUR_TAG="$(sed -n 's/^ *"tag": *"\([^"]*\)".*/\1/p' "$PREFIX/install.json" 2>/dev/null | sed -n 1p)"
if [ "$CUR_TAG" = "$TAG" ]; then
    log "install is already at $TAG — clearing stale pending pointer"
    drop_pending
    exit 0
fi

# ---- verify the whole transaction BEFORE touching anything -------------------
# A damaged stage clears the pointer AND the stage dir: the daemon's next
# cycle re-stages fresh instead of auto-exiting into the same failure forever.
drop_damaged() {
    log "$1 — dropping pointer and damaged stage so the updater re-stages"
    drop_pending
    rm -rf "${READY:?}"
    exit 0
}

[ -f "$READY/manifest.json" ] || drop_damaged "no ready manifest for $TAG"
[ -f "$STAGED/sot" ] || drop_damaged "staged sot missing"
[ -f "$STAGED/sotd" ] || drop_damaged "staged sotd missing"

# Archive digest (cheap) + per-file digests of the ACTUAL binaries we are
# about to install (the extracted tree is mutable independently of the
# archive).
GOT="$(sha_file "$READY/$ASSET")"
[ -n "$GOT" ] && [ "$GOT" = "$ASSET_SHA" ] || drop_damaged "staged archive digest mismatch"
if [ -f "$READY/files.sha256" ]; then
    if command -v sha256sum >/dev/null 2>&1; then
        (cd "$READY" && sha256sum -c --quiet files.sha256 >/dev/null 2>&1) \
            || drop_damaged "staged file digests do not verify"
    elif command -v shasum >/dev/null 2>&1; then
        (cd "$READY" && shasum -a 256 -c files.sha256 >/dev/null 2>&1) \
            || drop_damaged "staged file digests do not verify"
    fi
else
    log "note: stage has no files.sha256 (pre-C4 stage) — archive digest only"
fi

# Prepared worktree: exact commit, and no modified tracked files.
[ -d "$CHECKOUT" ] || { log "prepared checkout $CHECKOUT missing — dropping pointer"; drop_pending; exit 0; }
HEAD="$(git -C "$CHECKOUT" rev-parse HEAD 2>"$LOCK/head-error")"
HEAD_STATUS=$?
HEAD_ERROR="$(awk '{gsub(/\r/, " ")} NF {$1=$1; printf "%s%s", sep, $0; sep=" "}' "$LOCK/head-error")"
HEAD="$(printf '%s' "$HEAD" | awk '{gsub(/\r/, " ")} NF {$1=$1; printf "%s%s", sep, $0; sep=" "}')"
[ "$HEAD_STATUS" = 0 ] && [ "$HEAD" = "$COMMIT" ] || { log "prepared checkout HEAD ($HEAD) != pinned commit ($COMMIT); git exit $HEAD_STATUS: $HEAD_ERROR — dropping pointer"; drop_pending; exit 0; }
DIRTY="$(git -C "$CHECKOUT" status --porcelain -uno 2>/dev/null)"
[ -z "$DIRTY" ] || { log "prepared checkout has modified tracked files — dropping pointer"; drop_pending; exit 0; }

# ---- every backup, and last-good, before any replacement --------------------
# Each backup is written whole as <backup>.new, then last-good. Only when all
# of that is written does each .new move over its backup; a backup this apply
# has no new copy of belongs to an older apply and goes. A failure up to
# there removes every .new, keeps the old backups, replaces nothing and
# exits 1, so the backups always belong to the latest apply.
# The library comes from the commit being applied; an older target without
# one backs up and re-renders no unit or wrapper.
if [ -r "$CHECKOUT/scripts/lib/sot-daemon.sh" ]; then
    . "$CHECKOUT/scripts/lib/sot-daemon.sh" || { log "cannot read $CHECKOUT/scripts/lib/sot-daemon.sh — nothing replaced"; exit 1; }
fi
drop_new_backups() {
    rm -f "${PREFIX:?}/bin/sot.prev.new" "${PREFIX:?}/bin/sotd.prev.new" "${PREFIX:?}/bin/sot-capsule.prev.new" \
        "$PREFIX/bin/sot-webview.prev.new" "$PREFIX/bin/sot-apply.prev.new" "${UNIT_BAK:?}.new" "${WRAP_BAK:?}.new"
}
backup_failed() {
    drop_new_backups
    log "$1 — nothing replaced"
    exit 1
}
# A .new left by an interrupted apply must not be taken for this one's.
drop_new_backups || backup_failed "clearing an old backup's .new failed"
for b in sot sotd sot-capsule sot-webview sot-apply; do
    [ -f "$STAGED/$b" ] && [ -f "$PREFIX/bin/$b" ] || continue
    sot_install_copy "$PREFIX/bin/$b" "$PREFIX/bin/$b.prev.new" || backup_failed "backing up $b failed"
done
if command -v sot_backup_owned >/dev/null 2>&1; then
    sot_backup_owned "$PREFIX" "$UNIT_BAK.new" "$WRAP_BAK.new" || backup_failed "backing up the unit or wrapper failed"
fi
PREV_CHECKOUT="$(readlink "$PREFIX/repo/current" 2>/dev/null || echo "")"
{
    printf '{\n'
    printf '  "tag": "%s",\n' "$CUR_TAG"
    printf '  "checkout": "%s"\n' "$PREV_CHECKOUT"
    printf '}\n'
} > "$LASTGOOD.tmp" && mv -f "$LASTGOOD.tmp" "$LASTGOOD" \
    || { rm -f "${LASTGOOD:?}.tmp"; backup_failed "recording last-good failed"; }
publish_backup() {  # <backup>
    if [ -f "$1.new" ]; then mv -f "$1.new" "$1"; else rm -f "${1:?}"; fi
}
for b in sot sotd sot-capsule sot-webview sot-apply; do
    publish_backup "$PREFIX/bin/$b.prev" || backup_failed "publishing $PREFIX/bin/$b.prev failed"
done
publish_backup "$UNIT_BAK" || backup_failed "publishing $UNIT_BAK failed"
publish_backup "$WRAP_BAK" || backup_failed "publishing $WRAP_BAK failed"

# ---- the flip: binaries, then pointers — all-or-restore ----------------------
restore_previous() {
    log "$1 — restoring previous binaries and pointers"
    for r in sot sotd sot-capsule sot-webview sot-apply; do
        [ -f "$PREFIX/bin/$r.prev" ] || continue
        sot_install_copy "$PREFIX/bin/$r.prev" "$PREFIX/bin/$r" \
            || log "could not restore $PREFIX/bin/$r (backup kept at $PREFIX/bin/$r.prev)"
    done
    if [ -n "$PREV_CHECKOUT" ]; then
        ln -sfn "$PREV_CHECKOUT" "$PREFIX/repo/current" 2>/dev/null
        ln -sfn "$PREV_CHECKOUT" "$PREFIX/julia/current" 2>/dev/null
    fi
    restore_rendered
    # Pending stays: the stage verified clean, so the failure is local
    # (permissions, disk); retrying at the next launch is safe and fail-open.
    exit 0
}

# sot-apply itself is in the list: the new-inode mv is safe against the
# RUNNING copy of this script (sh keeps its fd on the old inode).
for b in sot sotd sot-capsule sot-webview sot-apply; do
    [ -f "$STAGED/$b" ] || continue
    if ! install -m 0755 "$STAGED/$b" "$PREFIX/bin/$b.new" 2>/dev/null \
       || ! mv -f "$PREFIX/bin/$b.new" "$PREFIX/bin/$b"; then
        restore_previous "installing $b failed"
    fi
    # macOS: curl'd staged files carry no quarantine attr, but strip
    # defensively (a browser-downloaded sideload does).
    command -v xattr >/dev/null 2>&1 && xattr -d com.apple.quarantine "$PREFIX/bin/$b" 2>/dev/null
done

ln -sfn "$CHECKOUT" "$PREFIX/repo/current" || restore_previous "flipping repo/current failed"
[ "$(readlink "$PREFIX/repo/current")" = "$CHECKOUT" ] || restore_previous "repo/current did not flip"
mkdir -p "$PREFIX/julia" && ln -sfn "$CHECKOUT" "$PREFIX/julia/current" \
    || restore_previous "flipping julia/current failed"

# ---- re-render the unit and wrapper this install owns -------------------------
# Before the install.json rewrite, so a failure here leaves the record naming
# the restored release.
if command -v sot_rerender_owned >/dev/null 2>&1; then
    sot_rerender_owned "$PREFIX" "$TARGET" "$CHECKOUT" \
        || restore_previous "re-rendering the unit or wrapper failed"
fi

# ---- rewrite install.json (preserve prefix/config/service) --------------
# The atomic mv names the new tag only once everything it describes is in
# place.
VERSION="${TAG#v}"
if [ -f "$PREFIX/install.json" ]; then
    if ! sed -e 's|"version": *"[^"]*"|"version": "'"$(sot_sed_literal "$VERSION")"'"|' \
             -e 's|"tag": *"[^"]*"|"tag": "'"$(sot_sed_literal "$TAG")"'"|' \
             -e 's|"commit": *"[^"]*"|"commit": "'"$(sot_sed_literal "$COMMIT")"'"|' \
             "$PREFIX/install.json" > "$PREFIX/install.json.tmp" \
       || ! mv -f "$PREFIX/install.json.tmp" "$PREFIX/install.json"; then
        restore_previous "rewriting install.json failed"
    fi
fi

# Success: arm the crash-loop health window, clear the pointer.
: > "$MARKER"
drop_pending

# ---- prune: keep the new and previous version dirs ---------------------------
PREV_KEEP="$(basename "$PREV_CHECKOUT" 2>/dev/null)"
for v in "$PREFIX/repo/versions"/*; do
    [ -d "$v" ] || continue
    case "$(basename "$v")" in
        "$TAG"|"$PREV_KEEP") ;;
        *)
            git -C "$PREFIX/repo/base" worktree remove --force "$v" 2>/dev/null || rm -rf "${v:?}"
            ;;
    esac
done
git -C "$PREFIX/repo/base" worktree prune 2>/dev/null

# Old staged release dirs FOR THIS TARGET (keep the just-applied one for
# re-verification; other targets' stages belong to other machines).
for d in "$UPDATES"/v[0-9]*-"$TARGET"; do
    [ -d "$d" ] || continue
    [ "$(basename "$d")" = "$TAG-$TARGET" ] || rm -rf "${d:?}"
done

log "APPLIED $TAG (previous: ${CUR_TAG:-unknown}; rollback state in $(basename "$LASTGOOD"))"
# A managed unit the update left with boot start off says so, with the one-line fix (the library is the applied checkout's;
# an older target without it says nothing).
if command -v sot_boot_off_line >/dev/null 2>&1 && sot_service_owned "$PREFIX" \
   && ! sot_boot_wired "$HOME/.config/systemd/user"; then
    log "$(sot_boot_off_line)"
fi

# The agent comm scripts follow the applied commit, on every role: an applied tag can change the comm protocol. The
# library is the applied checkout's; an older target without one refreshes nothing. Fail-open, like all of this, and
# bounded: its julia step is cut off at 30 s where `timeout` exists.
if command -v sot_comm_refresh >/dev/null 2>&1; then
    sot_comm_refresh "$CHECKOUT" || true
fi
exit 0
