#!/usr/bin/env bash
# test-build-webview-helper.sh: build-webview-helper.sh makes a computer that has the WebKitGTK 4.1 and GTK 3 libraries but
# not their development packages able to build the helper: pkg-config then answers for each library with the installed
# version, the links resolve, cargo is run with the helper's feature and the stand-ins on its path, and where pkg-config
# already knows the libraries nothing is written. cargo is a recording stub, so no crate is built or downloaded. A
# computer without the runtime (or not Debian-family) skips with its reason and exits 0. Exit: failed checks.
set -u
script=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/build-webview-helper.sh
libdir=${LIBDIR:-/usr/lib/$(uname -m)-linux-gnu}
for need in dpkg dpkg-query pkg-config realpath; do
    command -v "$need" > /dev/null || { echo "SKIP: no $need on this computer"; exit 0; }
done
[ -e "$libdir/libwebkit2gtk-4.1.so.0" ] || { echo "SKIP: this computer has no WebKitGTK 4.1 runtime in $libdir"; exit 0; }

base="${TMPDIR:-/tmp}"
work=$(mktemp -d "${base%/}/webview-helper-test-XXXXXX") || exit 2
trap 'rm -rf "${work:?}"' EXIT
fail=0
check() { if eval "$2"; then echo "PASS: $1"; else echo "FAIL: $1"; fail=$((fail + 1)); fi; }

# a cargo that records its arguments and the pkg-config search path it was given
mkdir -p "$work/bin" "$work/none"
cat > "$work/bin/cargo" << 'EOF'
#!/bin/sh
echo "$@" > "$STUB_DIR/args"
echo "${PKG_CONFIG_PATH:-}" > "$STUB_DIR/path"
EOF
chmod +x "$work/bin/cargo"
export STUB_DIR="$work"

# case 1: pkg-config knows none of the libraries (its search is limited to an empty folder)
mkdir -p "$work/target/keep"
echo kept > "$work/target/keep/file"
out=$(env -u PKG_CONFIG_PATH PKG_CONFIG_LIBDIR="$work/none" CARGO_TARGET_DIR="$work/target" PATH="$work/bin:$PATH" bash "$script" 2>&1); rc=$?
check "no development files: the script ends well" '[ "$rc" = 0 ]'
check "it builds the helper, locked, with the feature" 'grep -q -- "--features helper" "$work/args" && grep -q -- "--locked" "$work/args" && grep -q -- "--bin sot-webview" "$work/args"'
path=$(cat "$work/path" 2>/dev/null)
check "cargo's pkg-config path is the stand-ins, under the target folder" '[ "$path" = "$work/target/webview-sysroot/pkgconfig" ]'
check "the target folder's other contents stay" '[ "$(cat "$work/target/keep/file")" = kept ]'
for pc in webkit2gtk-4.1 gtk+-3.0 gdk-x11-3.0 javascriptcoregtk-4.1; do
    v=$(env PKG_CONFIG_PATH="$path" PKG_CONFIG_LIBDIR="$work/none" pkg-config --modversion "$pc" 2>&1)
    check "$pc answers with a version ($v)" 'case "$v" in [0-9]*.[0-9]*) true ;; *) false ;; esac'
done
flags=$(env PKG_CONFIG_PATH="$path" PKG_CONFIG_LIBDIR="$work/none" pkg-config --libs webkit2gtk-4.1 2>&1)
check "the link flags name a library that resolves" 'case "$flags" in *-lwebkit2gtk-4.1*) [ -e "$work/target/webview-sysroot/lib/libwebkit2gtk-4.1.so" ] ;; *) false ;; esac'

# a first argument that names a folder of the caller's is cargo's, never a folder to replace
mkdir -p "$work/cwd/test"
echo kept > "$work/cwd/test/keep.txt"
(cd "$work/cwd" && env -u PKG_CONFIG_PATH PKG_CONFIG_LIBDIR="$work/none" CARGO_TARGET_DIR="$work/target" PATH="$work/bin:$PATH" bash "$script" test > /dev/null 2>&1)
check "a folder of the caller's named like a cargo command stays" '[ "$(cat "$work/cwd/test/keep.txt" 2>/dev/null)" = kept ] && [ "$(cat "$work/args")" = test ]'

# case 2: pkg-config already knows them (the case 1 stand-ins serve as installed development files): nothing is written,
# and the arguments go to cargo as they are
rm -f "$work/args"
out=$(env PKG_CONFIG_PATH="$work/target/webview-sysroot/pkgconfig" PKG_CONFIG_LIBDIR="$work/none" CARGO_TARGET_DIR="$work/second" PATH="$work/bin:$PATH" bash "$script" test -p sot-webview 2>&1); rc=$?
check "development files present: the script ends well" '[ "$rc" = 0 ]'
check "development files present: no stand-in is written" '[ ! -e "$work/second" ]'
check "development files present: cargo gets the caller's arguments" '[ "$(cat "$work/args")" = "test -p sot-webview" ]'

# case 3: a runtime that is missing is named
out=$(env -u PKG_CONFIG_PATH PKG_CONFIG_LIBDIR="$work/none" LIBDIR="$work/none" CARGO_TARGET_DIR="$work/third" PATH="$work/bin:$PATH" bash "$script" 2>&1); rc=$?
check "no runtime: the script fails, naming it" '[ "$rc" != 0 ] && case "$out" in *"no run-time library"*) true ;; *) false ;; esac'

echo "failed: $fail"
exit "$fail"
