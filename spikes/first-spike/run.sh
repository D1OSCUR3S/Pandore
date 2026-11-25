#!/bin/sh
# First spike: build and run, or test.
#   ./run.sh         build the addon, the host and the shell, then start the shell
#   ./run.sh build   build only
#   ./run.sh test    build the addon, then run the host tests
# Stop the shell with Ctrl-C.
set -eu

ROOT=$(cd "$(dirname "$0")" && pwd)
cd "$ROOT"

echo "== addon (wasm32-unknown-unknown)"
cargo build --release --locked -p addon-counter --target wasm32-unknown-unknown

if [ "${1:-run}" = "test" ]; then
    echo "== host tests"
    exec cargo test --release --locked -- --nocapture --test-threads=1
fi

# Package = manifest + strings + module, assembled outside the source tree.
PKG="$ROOT/target/package/counter"
rm -rf "$PKG"
mkdir -p "$PKG"
cp addon-counter/manifest.toml "$PKG/"
cp -R addon-counter/locales "$PKG/"
cp target/wasm32-unknown-unknown/release/addon_counter.wasm "$PKG/counter.wasm"

echo "== host (static library)"
cargo build --release --locked -p pandore-spike-host

echo "== shell (SwiftPM)"
(cd shell-macos && swift build -c release -Xlinker -L -Xlinker "$ROOT/target/release")

[ "${1:-run}" = "build" ] && exit 0

echo "== run"
exec "$ROOT/shell-macos/.build/release/PandoreSpikeShell" "$PKG"
