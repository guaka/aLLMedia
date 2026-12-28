#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
export MEDIA_FINDER_KEYWORDS_ONLY=1
if [ -z "${CHROMIUM:-}" ]; then
  CHROMIUM=$(node -p "require('playwright').chromium.executablePath()")
  export CHROMIUM
fi
npm run build
git diff --exit-code -- dist/
cargo test --release --locked
cargo build --release --locked
for check in check-drop check check-reader check-player check-saved; do
  node "scripts/$check.mjs"
done
