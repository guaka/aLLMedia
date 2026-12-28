#!/bin/sh
set -eu
cd "$(dirname "$0")"
if [ "$(uname -s)" != Darwin ]; then echo "Use cargo run --release on Linux."; exit 1; fi
if ! xcode-select -p >/dev/null 2>&1; then
  echo 'Install Apple developer tools with xcode-select --install and run again.'; exit 1
fi
if ! command -v cargo >/dev/null; then
  echo 'Install Rust from https://rustup.rs and reopen Terminal.'; exit 1
fi
echo 'Building aLLMedia locally…'
cargo build --locked --release
echo 'Open the private address below in your browser. Press Ctrl+C to stop.'
exec ./target/release/media-finder "$@"
