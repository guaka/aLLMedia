# Building aLLMedia 0.1.3 (development)

Build 0.1.3 from this checkout. For the [previous 0.1.2 release](https://github.com/guaka/aLLMedia/releases/tag/v0.1.2), use the attached `aLLMedia-0.1.2-source.zip`. The original tag predates the source import, so the automatic GitHub source archives contain only the initial README.

## Run the application from source

Use Rust 1.85 or later with Cargo, and a C compiler for bundled SQLite. Install Apple Command Line Tools to build on macOS. IMDb lookups and Project Gutenberg downloads require `/usr/bin/curl` at runtime. Work in the project root.

```sh
cargo run --release --locked
```

Cargo embeds the checked-in interface. For interface edits, use Node 24, run `npm ci` and `npm run build`, and commit the updated files in `dist/`. The executable starts a loopback service and prints a private URL. See [README](README.md) for indexing and tests.

On Linux x86-64 and Apple Silicon, source builds automatically download and verify Qwen and its runtime on first launch. Set `MEDIA_FINDER_KEYWORDS_ONLY=1` to skip this step. On Mac, `sh "Start aLLMedia.command"` also builds and starts the browser-based app and uses the same automatic setup. Intel Macs use keywords.

## Package the Mac app

The packager expects both macOS release binaries, the Apple Silicon llama.cpp archive, Qwen weights, and Python 3.11 or later. macOS uses the built-in `codesign` tool. Cross-builds use `rcodesign` (tested with 0.29.0). The following commands target an Apple Silicon build host with Rust installed via rustup. The original 0.1.3 release was cross-compiled on Linux. GitHub Actions builds on macOS. Interactive launch testing remains manual.

```sh
# Frontend dependencies are needed only when editing the interface.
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

Set `RCODESIGN` to an absolute executable path if needed. The script checks the hashes of both downloaded assets, combines the architectures, signs the bundle ad hoc, checks code page hashes, and writes `.local/releases/aLLMedia-0.1.3-macOS.zip`. These checks do not establish notarization. Verify on a Mac with `codesign --verify --deep --strict --verbose=2 aLLMedia.app` after extraction and test launch, folder drops, local playback, saving media and reading a downloaded EPUB after restarting.

## Browser preview

In a Git checkout, run `npm run build` then `python3 scripts/package-mac.py`. Open `dist/Preview.html` in a browser. The script also produces a developer archive with tracked source and the compiled UI. Drop files or folders to play local media and read EPUBs. The preview has no local LLM, IMDb service, in-app downloads or persistent media library. Film searches use Wikipedia and public book links open Project Gutenberg.

## Source layout

- `src/lib.rs` and `src/inference.rs` implement the session, SQLite search and constrained model runner.
- `src/main.rs` and `src/mac.rs` implement the loopback server and native Mac shell.
- `src/App.svelte`, `src/conversation.js` and `src/drop.js` handle chat, local commands, playback and folder drops.
- `src/catalogs.js`, `src/imdb.rs` and `src/youtube.js` handle catalog metadata.
- `src/saved.rs` stores verified copies of user-provided audio and video.
- `src/books.rs`, `src/epub.js` and `src/Reader.svelte` handle Gutenberg downloads, EPUB extraction, reading and progress.
- `scripts/` holds tests, sandbox launchers, the model grammar, packaging tools, app icon and licenses for Qwen and fflate.

Keep model weights, downloaded tools, generated bundles, dependencies and personal media outside Git. For future releases, tag the exact source commit used to build the app.

## Pull request checks

Use a dedicated branch and open a draft pull request against `main`. The CI workflow runs on pull requests and pushes to `main`. New pushes cancel older runs for the same PR. GitHub Actions uses read-only repository access. These checks do not publish releases.

To reproduce the Linux job with Node 24 and Rust installed, run the following in a clean checkout.

```sh
# Frontend dependencies are needed only when editing the interface.
npm ci
npx --no-install playwright install --with-deps chromium
npm run ci
```

Set `CHROMIUM` to an existing Chromium executable to skip the browser installation. The script builds the UI before Rust, runs the Rust tests and checks chat, catalog links, folder drops, reading, playback and persistence. It uses mocked catalogs and keyword mode to avoid model downloads. Follow the [README checks](README.md#checks) for real Qwen inference.

The macOS job tests the native app feature, builds both architectures, downloads the pinned model and runtime, and signs the app ad hoc. It extracts the ZIP and checks the signature, both architectures, helper permissions and model bytes before uploading.

To try a CI build, open **Actions → CI**, select a successful run, and download the **aLLMedia-macOS-…zip** artifact within three days. Extract it and open `aLLMedia.app`. The suffix identifies the tested commit, which can be a temporary merge commit for a PR. These builds are not notarized. macOS may block them. Test launch and playback manually before releasing.
