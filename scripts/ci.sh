#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
export MEDIA_FINDER_KEYWORDS_ONLY=1
cargo test --release --locked
if [ "$(uname -s)" = Darwin ]; then
  cargo build --release --locked
  sh scripts/check-native.sh
fi
