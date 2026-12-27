#!/bin/sh
set -eu
cd "$(dirname "$0")"
if [ "$(uname -s)" != Darwin ]; then echo "Use npm start on Linux."; exit 1; fi
if ! xcode-select -p >/dev/null 2>&1; then
  echo 'Install Apple developer tools with xcode-select --install and run again.'; exit 1
fi
if ! command -v cargo >/dev/null; then
  echo 'Install Rust from https://rustup.rs and reopen Terminal.'; exit 1
fi
if [ ! -f dist/app.js ]; then npm ci && npm run build; fi
echo 'Building Media Finder locally…'
cargo build --locked --release
if [ "$(uname -m)" = arm64 ] && [ -x /usr/bin/sandbox-exec ]; then
  echo 'Setting up offline Qwen (about 415 MB on first launch)…'
  if sh scripts/setup.sh; then
    echo 'Checking sandboxed inference…'
    if ! cargo test --locked --release --lib real_model -- --ignored; then
      echo 'Qwen self-test failed. Continuing with keyword search.'
      export MEDIA_FINDER_KEYWORDS_ONLY=1
    fi
  else
    echo 'Model setup failed. Continuing with keyword search.'
    export MEDIA_FINDER_KEYWORDS_ONLY=1
  fi
else
  echo 'Keyword mode. AI requires Apple Silicon and sandbox-exec.'
fi
echo 'Open the private address below in your browser. Press Ctrl+C to stop.'
exec ./target/release/media-finder "$@"
