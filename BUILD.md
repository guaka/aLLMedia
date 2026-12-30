# Building aLLMedia for macOS

Use macOS 12 or later, Rust 1.91+ with Cargo, and Xcode or the Command Line Tools. The build script compiles the Objective-C AppKit and AVKit sources using Clang. SQLite and the BitTorrent engine build from Rust dependencies. The desktop app needs no Node.js installation or web assets.

```sh
export MACOSX_DEPLOYMENT_TARGET=12.0
cargo run --locked --release
```

On Apple Silicon, the first source launch can download the verified model and runtime. Set `MEDIA_FINDER_KEYWORDS_ONLY=1` to skip setup and inference. Rebuild if you move the checkout because the local resource directory is fixed at compile time. The `mac-app` Cargo feature remains accepted for older build commands.

## Tests

```sh
sh scripts/ci.sh
```

This runs the Rust tests in keyword mode. On macOS it also builds the app and runs native checks and a two-launch AppKit test with Python 3.9+. Run `python3 scripts/check-e2e.py` in a graphical session to run just that scenario. The test app runs in the background without showing windows or taking focus. It launches twice with temporary chat and library storage, checks the UTC build timestamp, saves generated audio, removes the original and verifies private search and chat restoration after restart. The build timestamp defaults to compilation time and honors `SOURCE_DATE_EPOCH` (Unix seconds).

On macOS, install `rustup component add llvm-tools-preview` and run `python3 scripts/coverage.py` for line coverage. Add `--real-model` for the installed model or `--live-archive` for the public Archive metadata check. The E2E scenario runs separately from coverage. GitHub Actions updates a single PR comment with coverage, E2E, Rust, native and packaging results when CI finishes.

The transfer test uses two loopback peers and synthetic bytes with public discovery disabled. The Mac Plex test uses a loopback server and prepares generated silence in AVPlayer without starting playback. To check Internet Archive search and torrent metadata over HTTPS without starting a swarm, run `cargo test --locked --release live_archive_metadata -- --ignored`.

The standard PR run uses a sandboxed model fixture and loopback Archive responses for offline line coverage. To also check real inference and the live Archive service on Apple silicon, install the verified runtime and weights with `sh scripts/setup.sh`, then run `python3 scripts/coverage.py --real-model --live-archive`.

After installing verified weights and the runtime, run the optional model check separately.

```sh
cargo test --locked --release real_model -- --ignored --nocapture
```

For manual checks, launch the app, add a folder with an EPUB and local audio or video, and run a **Local only** search. Confirm playback, pause, resume, saving a separate copy, chapter navigation and progress after a restart. Check online catalog links separately. Avoid sending personal filenames to providers.

## Package an Apple Silicon app locally

```sh
sh scripts/setup.sh
cargo build --locked --release
python3 scripts/bundle-mac.py --local release
```

This produces `target/release/aLLMedia.app`. Move an existing bundle aside first. Use `--local debug` after `cargo build --locked` for a development app. The packager checks the model and runtime archives, signs nested helpers and the app ad hoc, and verifies the signature.

## Package the universal Mac ZIP

Run on Apple Silicon using rustup and Python 3.9+.

```sh
sh scripts/setup.sh
cp .local/llama.tar.gz .local/mac.tar.gz
rustup target add aarch64-apple-darwin x86_64-apple-darwin
export MACOSX_DEPLOYMENT_TARGET=12.0
for arch in aarch64 x86_64; do
  cargo build --locked --release --target "$arch-apple-darwin"
done
python3 scripts/bundle-mac.py
```

Extract `.local/releases/aLLMedia-0.1.3-macOS.zip` and run `codesign --verify --deep --strict --verbose=2 aLLMedia.app`. The app uses an ad hoc signature and is not notarized. macOS may block it. Test launch and playback on each supported architecture before release.

## Source layout

- `src/lib.rs`, `src/storage.rs`, `src/saved.rs` and `src/books.rs` manage indexing, local file access, saved copies, downloads and progress.
- `src/conversation.rs`, `src/catalogs.rs`, `src/imdb.rs` and `src/inference.rs` handle search plans, catalog metadata and local model execution.
- `src/desktop.rs` implements desktop actions. `src/mac.rs` connects them directly to `src/mac/App.m` and `src/mac/Reader.m`. The Rust bridge exchanges in-memory data. The reader decodes ZIP entries with the system libarchive and renders plain text.
- `scripts/` holds packaging, model setup, sandbox launchers, checks, the model grammar, icon and Qwen license.

Use a dedicated branch and open a draft pull request against `main`. CI tests the Rust core on Linux and builds both Mac architectures. The Mac job checks the signature, linked frameworks, helpers and bundled model before uploading a short-lived artifact. These checks do not publish releases.
