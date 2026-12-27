#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
mkdir -p .local
cd .local
get() {
  if ! echo "$2  $1" | sha256sum -c --status 2>/dev/null; then
    if ! echo "$2  $1.part" | sha256sum -c --status 2>/dev/null; then
      curl --proto '=https' --proto-redir '=https' -fLsS --max-filesize "$3" "$4" -o "$1.part"
    fi
    echo "$2  $1.part" | sha256sum -c -
    mv "$1.part" "$1"
  fi
}
get llama.tar.gz 225f8bc8050b5a897390e2d686dff5c61603c1f830351d2c2563855ad09f9dd5 250000000 https://github.com/ggml-org/llama.cpp/releases/download/b13735/llama-b13735-bin-ubuntu-x64.tar.gz
mkdir -p llama
tar -xzf llama.tar.gz -C llama --strip-components=1
get model ac2d97712095a558e31573f62f466a3f9d93990898b0ec79d7c974c1780d524a 396705472 https://huggingface.co/unsloth/Qwen3-0.6B-GGUF/resolve/main/Qwen3-0.6B-Q4_K_M.gguf
