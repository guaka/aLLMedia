# Building aLLMedia 0.1.2

The Mac app is available on the [release page](https://github.com/guaka/aLLMedia/releases/tag/v0.1.2). For this version, use the attached aLLMedia-0.1.2-source.zip for source. The original tag predates the source import, so the automatic GitHub source archives contain only the initial README.

## Run the application from source

Use Node 24, npm, Rust 1.85 or later with Cargo, and a C compiler for bundled SQLite. On macOS install Apple Command Line Tools. Work in the project root.

```sh
npm ci
npm run build
cargo build --locked --release
./target/release/media-finder
```

Build the web interface first because Rust embeds files from `dist/`. Repeat both builds after UI edits. The executable starts a loopback service and prints a private URL. See [README](README.md) for indexing and tests.

On Linux x86-64 or Apple Silicon, run `sh scripts/setup.sh` before starting the service for optional local inference. This downloads and verifies the model and runtime. On Mac, `sh "Start aLLMedia.command"` also builds and starts the browser-based app and checks inference. Intel Macs use keywords.

## Package the Mac app

The packager expects both macOS release binaries, the Apple Silicon llama.cpp archive, Qwen weights, Python 3.11 or later and `rcodesign` (tested with 0.29.0). The following commands target an Apple Silicon build host with Rust installed via rustup. The distributed binary was cross-compiled on Linux. Native macOS build and launch testing remain outstanding.

```sh
npm ci
npm run build
sh scripts/setup.sh
cp .local/llama.tar.gz .local/mac.tar.gz
rustup target add aarch64-apple-darwin x86_64-apple-darwin
export MACOSX_DEPLOYMENT_TARGET=12.0
for arch in aarch64 x86_64; do
  cargo build --locked --release --features mac-app --target "$arch-apple-darwin"
done
python3 scripts/bundle-mac.py
```

Set `RCODESIGN` to an absolute executable path if needed. The script checks the hashes of both downloaded assets, combines the architectures, signs the bundle ad hoc, checks code page hashes, and writes `.local/releases/aLLMedia-0.1.2-macOS.zip`. These checks do not establish notarization. Verify on a Mac with `codesign --verify --deep --strict --verbose=2 aLLMedia.app` after extraction and test launch, folder selection, online search and local playback.

## Browser preview

In a Git checkout, run `npm run build` then `python3 scripts/package-mac.py`. Open `dist/Preview.html` in a browser. The script also produces a developer archive with tracked source and the compiled UI. The preview has no local LLM. Use Choose media to add local files.

## Source layout

- `src/lib.rs` and `src/inference.rs` implement the session, SQLite search and constrained model runner.
- `src/main.rs` and `src/mac.rs` implement the loopback server and native Mac shell.
- `src/App.svelte`, `src/catalogs.js` and `src/youtube.js` implement the conversation, provider lookups and playback controls.
- `scripts/` holds tests, sandbox launchers, the model grammar, packaging tools, app icon and Qwen license.

Keep model weights, downloaded tools, generated bundles, dependencies and personal media outside Git. For future releases, tag the exact source commit used to build the app.
