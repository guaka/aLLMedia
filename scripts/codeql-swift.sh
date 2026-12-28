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
    xcrun swiftc -sdk "$(xcrun --sdk iphonesimulator --show-sdk-path)" \
        -target arm64-apple-ios17.0-simulator -swift-version 5 \
        -import-objc-header mobile/ios/App/Core.h -module-name aLLMedia \
        -whole-module-optimization -emit-object mobile/ios/App/*.swift -o "$out/app.o"
fi
