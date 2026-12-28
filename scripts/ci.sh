#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
export MEDIA_FINDER_KEYWORDS_ONLY=1
cargo test --release --locked
if [ "$(uname -s)" = Darwin ]; then
  cargo build --release --locked
  python3 scripts/check-reader.py
  clang -fobjc-arc -fblocks -Isrc/mac -DAM_VERSION='"test"' -DAM_BUILD_EPOCH=0 \
    tests/controls.m src/mac/Reader.m src/mac/PDFReader.m -framework PDFKit -framework AppKit -framework Foundation \
    -framework AVKit -framework AVFoundation -framework CoreMedia -larchive -o target/check-controls
  target/check-controls
fi
