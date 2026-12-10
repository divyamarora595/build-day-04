#!/bin/sh
# Build whykilled and install it. Usage: ./install.sh [--uninstall]
# Installs to $PREFIX/bin (default ~/.local/bin). No root needed.
set -eu
PREFIX=${PREFIX:-$HOME/.local}
BIN="$PREFIX/bin/whykilled"
if [ "${1:-}" = "--uninstall" ]; then
  rm -f "$BIN" && echo "removed $BIN"
  exit 0
fi
[ "$(uname -s)" = Linux ] || { echo "whykilled works on Linux only" >&2; exit 1; }
command -v cargo >/dev/null 2>&1 || { echo "cargo not found: install Rust from https://rustup.rs" >&2; exit 1; }
cd "$(dirname "$0")"
cargo build --release --locked
mkdir -p "$PREFIX/bin"
install -m 755 target/release/whykilled "$BIN"
echo "installed $BIN"
case ":$PATH:" in *":$PREFIX/bin:"*) ;; *) echo "add $PREFIX/bin to your PATH" ;; esac
