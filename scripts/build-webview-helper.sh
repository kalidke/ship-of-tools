#!/usr/bin/env bash
# build-webview-helper.sh [CARGO ARGS...]: build the Linux web view helper (`sot-webview`, the sot-webview crate's
# `helper` feature) on a computer that has the WebKitGTK 4.1 and GTK 3 libraries but not their development packages.
#
# The gtk-rs and WebKitGTK `-sys` crates ask pkg-config for a version to compare and for link flags, and read no header.
# So when pkg-config does not know the libraries, this writes stand-ins in `webview-sysroot` under cargo's target folder
# (CARGO_TARGET_DIR, else rust/target), replacing that folder alone: symlinks named as the linker expects
# (libgtk-3.so -> libgtk-3.so.0) and `.pc` files carrying the version (the upstream version of the package that owns each
# library) and the link flags. It installs nothing, needs no root and downloads nothing but the crates. Where pkg-config
# already knows them (the development packages are installed) nothing is written.
# Without CARGO ARGS it builds the helper, release, locked; with them it runs `cargo CARGO ARGS` in the same environment
# (how a test run of the feature gets its libraries). Debian-family only: it reads versions with dpkg.
set -eu
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
libdir=${LIBDIR:-/usr/lib/$(uname -m)-linux-gnu}

if ! pkg-config --exists webkit2gtk-4.1 gtk+-3.0 gdk-x11-3.0; then
  sysroot=$(realpath -m "${CARGO_TARGET_DIR:-$here/../rust/target}")/webview-sysroot
  rm -rf "${sysroot:?}"
  mkdir -p "$sysroot/lib" "$sysroot/pkgconfig"
  # pc name | name the linker looks for | installed file
  table='
glib-2.0|glib-2.0|libglib-2.0.so.0
gobject-2.0|gobject-2.0|libgobject-2.0.so.0
gio-2.0|gio-2.0|libgio-2.0.so.0
cairo|cairo|libcairo.so.2
cairo-gobject|cairo-gobject|libcairo-gobject.so.2
pango|pango-1.0|libpango-1.0.so.0
atk|atk-1.0|libatk-1.0.so.0
gdk-pixbuf-2.0|gdk_pixbuf-2.0|libgdk_pixbuf-2.0.so.0
gdk-3.0|gdk-3|libgdk-3.so.0
gdk-x11-3.0|gdk-3|libgdk-3.so.0
gtk+-3.0|gtk-3|libgtk-3.so.0
libsoup-3.0|soup-3.0|libsoup-3.0.so.0
javascriptcoregtk-4.1|javascriptcoregtk-4.1|libjavascriptcoregtk-4.1.so.0
webkit2gtk-4.1|webkit2gtk-4.1|libwebkit2gtk-4.1.so.0
x11|X11|libX11.so.6
'
  while IFS='|' read -r pc lname soname; do
    [ -n "$pc" ] || continue
    [ -e "$libdir/$soname" ] || { echo "no run-time library $libdir/$soname: install the WebKitGTK 4.1 runtime" >&2; exit 1; }
    ln -sf "$libdir/$soname" "$sysroot/lib/lib$lname.so"
    pkg=$(dpkg -S "$(realpath "$libdir/$soname")" 2>/dev/null | sed -n '1s/:.*//p')
    [ -n "$pkg" ] || { echo "no package owns $libdir/$soname" >&2; exit 1; }
    # the Debian version without its epoch and without anything from the first '-', '+' or '~'
    ver=$(dpkg-query -W -f='${Version}' "$pkg" | sed -e 's/^[0-9]*://' -e 's/[-+~].*$//')
    {
      echo "libdir=$sysroot/lib"
      case "$pc" in gdk-3.0 | gtk+-3.0) echo "targets=broadway wayland x11" ;; esac
      printf 'Name: %s\nDescription: stand-in for the development package (link flags and version only)\n' "$pc"
      printf 'Version: %s\nLibs: -L${libdir} -l%s\nCflags:\n' "$ver" "$lname"
    } > "$sysroot/pkgconfig/$pc.pc"
  done <<EOF
$table
EOF
  PKG_CONFIG_PATH=$sysroot/pkgconfig${PKG_CONFIG_PATH:+:$PKG_CONFIG_PATH}
  export PKG_CONFIG_PATH
  echo "build-webview-helper: stand-in development files in $sysroot" >&2
fi

cd "$here/../rust"
if [ "$#" -eq 0 ]; then
  set -- build --release --locked -p sot-webview --features helper --bin sot-webview
fi
exec cargo "$@"
