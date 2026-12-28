#!/bin/sh
set -eu
cd "$(dirname "$0")"
ndk="${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/27.2.12479018}"
bin="$ndk/toolchains/llvm/prebuilt/$(uname -s | tr A-Z a-z)-x86_64/bin"
export RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384"
for abi in arm64-v8a x86_64; do
    case "$abi" in
        arm64-v8a) target=aarch64-linux-android ;;
        x86_64) target=x86_64-linux-android ;;
    esac
    key=$(echo "$target" | tr 'a-z-' 'A-Z_')
    env "CARGO_TARGET_${key}_LINKER=$bin/${target}26-clang" \
        cargo build --locked --release --manifest-path ../core/Cargo.toml --target "$target" ${AM_KOKORO:+--features=kokoro} ${AM_ASSISTANT:+--features=assistant}
    mkdir -p "app/src/main/jniLibs/$abi"
    cp "../core/target/$target/release/liballmedia.so" "app/src/main/jniLibs/$abi/"
done
