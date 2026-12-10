#!/bin/sh
# Build the demo binary and one symlink per case into demo/bin/.
set -e
cd "$(dirname "$0")"
cargo build --release
mkdir -p bin
for n in slow fast burst split8 worker slow2 fast2 hold sigkill exit137 survive work tree; do
  ln -sf ../target/release/wkdemo "bin/wk_$n"
done
echo "built $(pwd)/bin"
