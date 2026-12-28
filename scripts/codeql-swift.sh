#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT

# The desktop playback probe is a standalone Swift program with no project.
xcrun swiftc tests/desktop/plex.swift -o "$out/plex"

# Mobile branches generate the Xcode project during CI. Compile the app
# directly for extraction, without linking the Rust library or booting iOS.
if [ -d mobile/ios/App ]; then
    sdk=$(xcrun --sdk iphonesimulator --show-sdk-path)
    dev=$(xcrun --sdk iphonesimulator --show-sdk-platform-path)/Developer
    compile() {
        xcrun swiftc -sdk "$sdk" -target arm64-apple-ios17.0-simulator \
            -swift-version 5 -whole-module-optimization -emit-object "$@"
    }
    compile -import-objc-header mobile/ios/App/Core.h -module-name aLLMedia \
        mobile/ios/App/*.swift -o "$out/app.o"
    compile -F "$dev/Library/Frameworks" -I "$dev/usr/lib" -module-name LibraryUITests \
        mobile/ios/Tests/*.swift -o "$out/tests.o"
fi
