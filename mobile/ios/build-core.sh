#!/bin/sh
set -eu
cd "$(dirname "$0")"
python3 ../../scripts/reader_fixtures.py ../build/fixtures
for target in aarch64-apple-ios aarch64-apple-ios-sim; do
    cargo rustc --manifest-path ../core/Cargo.toml --locked --target "$target" --release --crate-type staticlib ${AM_KOKORO:+--features=kokoro} ${AM_ASSISTANT:+--features=assistant}
done
