#!/bin/sh
# Pandore macOS shell: build, run or test. Run from anywhere.
#   shells/macos/build.sh build   build the core, the addons and the shell, assemble build/Pandore.app
#   shells/macos/build.sh run     build, then run the app in this terminal (logs stay visible)
#   shells/macos/build.sh test    core bridge tests, shell tests, localization check, Swift native addon
#   shells/macos/build.sh dmg OUT.dmg  pack build/Pandore.app in a styled drag-to-install disk image
#   shells/macos/build.sh native-archive   build, then zip each native package for a browser download check
# Stop a run with Ctrl-C.
set -eu

SHELL_DIR=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$SHELL_DIR/../.." && pwd)
APP="$SHELL_DIR/build/Pandore.app"
BRAND="$ROOT/docs/assets/brand"
# Addons shipped inside the app (docs/DECISIONS.md, "macOS shell from Step 5").
BUNDLED="notes metrics"
# Native addons shipped inside the app too (DECISIONS.md, music, terminal and hud bundled).
BUNDLED_NATIVE="music terminal hud"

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
    # Every SVG of the addon folder: the icon and the images its tree names.
    cp "$src/manifest.toml" "$src"/*.svg "$dest/"
    cp -R "$src/locales" "$dest/"
    cp "$ROOT/addons/target/wasm32-unknown-unknown/release/$module" "$dest/$module"
}

# Native reference addons (docs/DECISIONS.md, "Native tier from Step 6"), assembled
# as packages. Music and terminal are also copied into the app
# (BUNDLED_NATIVE). Their binaries keep the linker's ad hoc signature.
NATIVE="$SHELL_DIR/build/native"

native() {
    echo "== native addons"
    (cd "$ROOT" && cargo build --release --locked -p pandore-native-sdk -p pandore-terminal)
    # N-T12: a Swift native addon links the SDK's C ABI only, never the shell.
    if grep -nE '^import (PandoreShell|PandoreShellCore)' "$ROOT"/addons-native/music/*.swift "$ROOT"/addons-native/hud/*.swift; then
        echo "a Swift native addon imports a shell module" >&2
        exit 1
    fi
    mkdir -p "$SHELL_DIR/build/module-cache"
    rm -rf "$NATIVE"
    for name in terminal music hud; do
        src="$ROOT/addons-native/$name"
        mkdir -p "$NATIVE/$name/bin"
        cp "$src/manifest.toml" "$src/icon.svg" "$NATIVE/$name/"
        cp -R "$src/locales" "$NATIVE/$name/"
    done
    cp "$ROOT/addons-native/music/placeholder.svg" "$NATIVE/music/"
    cp "$ROOT/target/release/pandore-terminal" "$NATIVE/terminal/bin/"
    xcrun swiftc -O -swift-version 6 -module-cache-path "$SHELL_DIR/build/module-cache" \
        -I "$ROOT/addons-native/music/CPandoreNative" -L "$ROOT/target/release" \
        "$ROOT/addons-native/music/main.swift" -o "$NATIVE/music/bin/pandore-music"
    xcrun swiftc -O -swift-version 6 -module-cache-path "$SHELL_DIR/build/module-cache" \
        -I "$ROOT/addons-native/hud/CPandoreNative" -L "$ROOT/target/release" \
        "$ROOT/addons-native/hud/main.swift" -o "$NATIVE/hud/bin/pandore-hud"
    # Now Playing fallback (DECISIONS.md exception, 2026-11-29).
    mkdir -p "$NATIVE/music/lib"
    xcrun clang -O2 -dynamiclib -fblocks -framework CoreFoundation \
        "$ROOT/addons-native/music/nowplaying.c" -o "$NATIVE/music/lib/nowplaying.dylib"
    echo "native packages in $NATIVE"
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
    for a in $BUNDLED_NATIVE; do cp -R "$NATIVE/$a" "$APP/Contents/Resources/addons/$a"; done
    # PANDORE_SIGN_IDENTITY: the stable self-signed identity of releases
    # (DECISIONS.md, "macOS signing"), from PANDORE_SIGN_KEYCHAIN if set.
    # Unset: ad hoc, for local development. No entitlements (S4).
    codesign --force --sign "${PANDORE_SIGN_IDENTITY:--}" \
        ${PANDORE_SIGN_KEYCHAIN:+--keychain "$PANDORE_SIGN_KEYCHAIN"} "$APP"
}

build() {
    core
    addons
    swift_build
    native
    assemble
    echo "built $APP"
}

# Drag-to-install disk image from an already built Pandore.app. The background
# is docs/assets/brand/dmg-background.svg, rendered to Resources/dmg-background.tiff
# (1x and 2x). Icon positions below match the background.
dmg() {
    out=$1
    work="$SHELL_DIR/build/dmg"
    rw="$work/rw.dmg"
    rm -rf "$work" && mkdir -p "$work/root/.background" "$(dirname "$out")"
    cp -R "$APP" "$work/root/"
    ln -s /Applications "$work/root/Applications"
    cp "$SHELL_DIR/Resources/dmg-background.tiff" "$work/root/.background/background.tiff"
    hdiutil create -volname Pandore -srcfolder "$work/root" -fs HFS+ -format UDRW -ov "$rw"
    # Mounted under /Volumes so Finder sees it; the name can get a suffix if a Pandore volume is already mounted.
    dev=$(hdiutil attach "$rw" -readwrite -noverify -noautoopen | awk '/Apple_HFS/ {print $1}')
    vol=$(diskutil info "$dev" | sed -n 's/^ *Volume Name: *//p')
    # Finder stores the layout in the volume's .DS_Store. On a fresh volume it
    # often drops the view options on the first pass, so try up to 3 times.
    saved=
    for attempt in 1 2 3; do
    osascript <<EOF
tell application "Finder"
    set d to disk "$vol"
    open d
    -- Without this delay the view options apply to a window Finder then replaces.
    delay 1
    set w to container window of d
    set current view of w to icon view
    set toolbar visible of w to false
    set statusbar visible of w to false
    set bounds of w to {200, 120, 840, 548}
    set opts to icon view options of w
    set arrangement of opts to not arranged
    set icon size of opts to 96
    set text size of opts to 12
    set background picture of opts to (POSIX file "/Volumes/$vol/.background/background.tiff" as alias)
    set position of item "Pandore.app" of d to {200, 140}
    set position of item "Applications" of d to {440, 140}
    delay 1
    close w
end tell
EOF
    # Finder writes .DS_Store a few seconds after the window closes: wait for
    # the background entry before detaching, or the image ships without layout.
    i=0
    until LC_ALL=C grep -aq backgroundImageAlias "/Volumes/$vol/.DS_Store" 2>/dev/null || [ $i -ge 10 ]; do sleep 1; i=$((i + 1)); done
    if LC_ALL=C grep -aq backgroundImageAlias "/Volumes/$vol/.DS_Store"; then saved=1; break; fi
    echo "Finder did not save the window layout (attempt $attempt)" >&2
    done
    [ -n "$saved" ] || { hdiutil detach "$dev"; exit 1; }
    sync
    hdiutil detach "$dev"
    hdiutil convert "$rw" -format UDZO -imagekey zlib-level=9 -ov -o "$out"
    rm -rf "$work"
    echo "disk image $out"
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
    native
    echo "== Swift native addon"
    (cd "$ROOT" && PANDORE_MUSIC_PACKAGE="$NATIVE/music" \
        cargo test --locked -p pandore-native-tests --test swift_music -- --ignored)
    (cd "$ROOT" && PANDORE_HUD_PACKAGE="$NATIVE/hud" \
        cargo test --locked -p pandore-native-tests --test swift_hud -- --ignored)
    ;;
dmg)
    # Usage: build.sh dmg OUT.dmg (needs build/Pandore.app)
    dmg "${2:?usage: $0 dmg OUT.dmg}"
    ;;
native-archive)
    build
    for name in terminal; do
        rm -f "$NATIVE/pandore-$name.zip"
        (cd "$NATIVE" && ditto -c -k --keepParent "$name" "pandore-$name.zip")
        echo "archive $NATIVE/pandore-$name.zip"
    done
    ;;
*)
    echo "usage: $0 build|run|test|dmg OUT.dmg|native-archive" >&2
    exit 2
    ;;
esac
