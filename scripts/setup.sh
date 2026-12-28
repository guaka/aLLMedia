#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
mkdir -p .local
cd .local
case "$(uname -s)-$(uname -m)" in
  Darwin-arm64)
    archive=macos-arm64
    digest=2a8e235b089ba4153fda75624be15b431543e180b1824c9f8c4ea7cc7567d578
    checksum() { shasum -a 256 "$1" | cut -d ' ' -f1; }
    ;;
  Linux-x86_64)
    archive=ubuntu-x64
    digest=225f8bc8050b5a897390e2d686dff5c61603c1f830351d2c2563855ad09f9dd5
    checksum() { sha256sum "$1" | cut -d ' ' -f1; }
    ;;
  *) echo "No verified model runtime for this platform. Use keyword search." >&2; exit 1;;
esac
get() {
  if [ ! -f "$1" ] || [ "$(checksum "$1")" != "$2" ]; then
    if [ ! -f "$1.part" ] || [ "$(checksum "$1.part")" != "$2" ]; then
      curl -q --proto '=https' --proto-redir '=https' -fLsS --retry 3 --retry-max-time 180 \
        --connect-timeout 15 --max-time 600 --max-filesize "$3" "$4" -o "$1.part"
    fi
    [ "$(checksum "$1.part")" = "$2" ] || { echo "Invalid checksum for $1" >&2; exit 1; }
    mv "$1.part" "$1"
  fi
}
get llama.tar.gz "$digest" 250000000 "https://github.com/ggml-org/llama.cpp/releases/download/b13735/llama-b13735-bin-$archive.tar.gz"
mkdir -p llama
tar -xzf llama.tar.gz -C llama --strip-components=1
[ "${1:-}" != "--runtime-only" ] || exit 0
get model ac2d97712095a558e31573f62f466a3f9d93990898b0ec79d7c974c1780d524a 396705472 https://huggingface.co/unsloth/Qwen3-0.6B-GGUF/resolve/main/Qwen3-0.6B-Q4_K_M.gguf
