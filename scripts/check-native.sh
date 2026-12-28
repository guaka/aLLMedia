#!/bin/sh
set -eu
out=${COVERAGE_DIR:-target}
if [ -n "${COVERAGE_DIR:-}" ]; then
  set -- -fprofile-instr-generate -fcoverage-mapping
fi
python3 scripts/check-reader.py "$@"
clang "$@" -fobjc-arc -fblocks -Isrc/mac -DAM_VERSION='"test"' -DAM_BUILD_EPOCH=0 \
  tests/controls.m src/mac/Reader.m src/mac/PDFReader.m -framework PDFKit -framework AppKit -framework Foundation \
  -framework AVKit -framework AVFoundation -framework CoreMedia -larchive -o "$out/check-controls"
home=$(mktemp -d)
trap 'rm -rf "$home"' EXIT
HOME="$home" CFFIXED_USER_HOME="$home" "$out/check-controls"
