#!/bin/sh
# Pandore macOS shell: build, run or test. Run from anywhere.
#   shells/macos/build.sh build   build the core, the addons and the shell, assemble build/Pandore.app
#   shells/macos/build.sh run     build, then run the app in this terminal (logs stay visible)
#   shells/macos/build.sh test    core bridge tests, shell tests, localization check
# Stop a run with Ctrl-C.
set -eu

SHELL_DIR=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$SHELL_DIR/../.." && pwd)
APP="$SHELL_DIR/build/Pandore.app"
BRAND="$ROOT/docs/assets/brand"
# Addons shipped inside the app (docs/shell/OPEN-QUESTIONS-STEP5.md, S13).
BUNDLED="notes metrics"

core() {
    echo "== core bridge (static library)"
    (cd "$ROOT" && cargo build --release --locked -p pandore-ffi)
}

addons() {
    echo "== addons (wasm32-unknown-unknown)"
    (cd "$ROOT/addons" && cargo build --release --locked --target wasm32-unknown-unknown)
}

swift_build() {
    echo "== shell (SwiftPM)"
    (cd "$SHELL_DIR" && swift build -c release -Xlinker -L -Xlinker "$ROOT/target/release")
}

# A package is the manifest, the strings and the module, assembled.
package_addon() {
    name=$1
    src="$ROOT/addons/$name"
    module=$(sed -n 's/^module = "\(.*\)"/\1/p' "$src/manifest.toml")
    dest="$APP/Contents/Resources/addons/$name"
    mkdir -p "$dest"
    cp "$src/manifest.toml" "$dest/"
    cp -R "$src/locales" "$dest/"
    cp "$ROOT/addons/target/wasm32-unknown-unknown/release/$module" "$dest/$module"
}

icons() {
    res="$APP/Contents/Resources"
    set_dir="$SHELL_DIR/build/AppIcon.iconset"
    rm -rf "$set_dir"
    mkdir -p "$set_dir"
    for s in 16 32 128 256 512; do
        sips -z $s $s "$BRAND/pandore-logo.png" --out "$set_dir/icon_${s}x${s}.png" >/dev/null
        d=$((s * 2))
        sips -z $d $d "$BRAND/pandore-logo.png" --out "$set_dir/icon_${s}x${s}@2x.png" >/dev/null
    done
    iconutil -c icns "$set_dir" -o "$res/AppIcon.icns"
}

assemble() {
    echo "== bundle"
    rm -rf "$APP"
    mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
    cp "$SHELL_DIR/.build/release/PandoreShell" "$APP/Contents/MacOS/Pandore"
    cp "$SHELL_DIR/Resources/Info.plist" "$APP/Contents/Info.plist"
    xcrun xcstringstool compile "$SHELL_DIR/Resources/Localizable.xcstrings" \
        --output-directory "$APP/Contents/Resources"
    icons
    for a in $BUNDLED; do package_addon "$a"; done
    # Ad hoc signature for local development (S3). No entitlements (S4).
    codesign --force --sign - "$APP"
}

build() {
    core
    addons
    swift_build
    assemble
    echo "built $APP"
}

case "${1:-build}" in
build) build ;;
run)
    build
    echo "== run"
    exec "$APP/Contents/MacOS/Pandore"
    ;;
test)
    echo "== core bridge tests"
    (cd "$ROOT" && cargo test --locked -p pandore-ffi)
    core
    echo "== shell tests"
    (cd "$SHELL_DIR" && swift test -Xlinker -L -Xlinker "$ROOT/target/release")
    echo "== localization"
    swift "$SHELL_DIR/scripts/check-l10n.swift"
    ;;
*)
    echo "usage: $0 build|run|test" >&2
    exit 2
    ;;
esac
