# aLLMedia

**0.1.3 development build** · [Mac guide](MAC.md) · [Build from source](BUILD.md) · [Previous 0.1.2 release](https://github.com/guaka/aLLMedia/releases/tag/v0.1.2)

Search books, films, TV series and music in one conversation. Try “Find the movie Dune”, “the book instead” and “Tell me about the first result”. Ask for a recommendation or control playback with “pause”, “resume” and “play the second one”.

Drop folders into the app to add files for the session. **Save to aLLMedia** keeps a separate copy of supported audio or video from your device. Saved files can be up to 16 GiB each. Playback progress for those copies stays local. **Download EPUB** saves eligible Project Gutenberg editions to the app. **Read EPUB** opens a saved or dropped book with chapter navigation, adjustable text, themes and local progress. The text reader accepts unencrypted EPUBs up to 32 MiB, subject to expansion limits. It omits images, scripts and publisher styling.

The Rust library handles local search, file access and model validation. The Svelte interface runs in a browser or a native macOS window. The development executable still uses the original name `media-finder`.

## Run

Use a trusted checkout on Linux with Node 24, npm, Rust 1.85+ and a C compiler. IMDb and Project Gutenberg use `/usr/bin/curl`. For local inference install curl, GNU coreutils, tar, util-linux and Bubblewrap with user namespaces enabled. No root privileges are needed to run the app.

```sh
npm ci
./scripts/setup.sh
npm start
```

Open the full private link printed in the terminal on the same laptop. Try “Find the movie Dune” in the sample library. Follow up with “the book instead”. The composer shows model availability, and local results indicate which method ran. Stop the service with Ctrl+C. Skip setup for keyword-only use.

After building, start directly with your own folders. Supply only directories you want indexed. Repeat arguments as needed.

```sh
./target/release/media-finder book="$HOME/Books" movie="$HOME/Movies" music="$HOME/Music" series="$HOME/Shows"
```

The command-line scanner uses filenames and extensions only. It skips hidden entries and symlinks, visits up to 24 directory levels and stops with an error above 50,000 entries. The first 100 matches are shown. Restart to rescan. Rebuild if you move the checkout because the local runtime location is fixed at build time.

## Trust boundaries

- Setup downloads [Qwen3 0.6B Q4_K_M](https://huggingface.co/unsloth/Qwen3-0.6B-GGUF) and [llama.cpp b13735](https://github.com/ggml-org/llama.cpp/releases/tag/b13735). It checks pinned SHA-256 digests before installation. Keep the checkout and ignored .local directory private and trusted. The app verifies the model at startup. It does not update itself.
- The inference subprocess receives just the prompt over stdin. On Apple Silicon the launcher tests a deny-by-default sandbox-exec policy with CPU and wall-clock limits. On Linux, Bubblewrap isolates networking and mounts a minimal runtime, model, grammar, system libraries and private process view. The Linux runner limits memory, time and generated tokens. Failure falls back to keyword search without retrying outside the sandbox.
- For searches, Rust validates the model’s category and restricts title words to the query. For questions, the model can receive recent turns and result summaries. Its answer is displayed as text and cannot trigger actions. Model replies and classifications can be inaccurate. Set `MEDIA_FINDER_KEYWORDS_ONLY=1` before launch to disable inference.
- The browser uses a random per-run link, loopback binding, exact host and origin checks, a session header and a restrictive content security policy. Keep the link private. The session token stays in tab storage. Do not expose the port through a proxy. The service assumes a trusted local machine.
- Title searches normally send terms to online catalogs. Use `local: Dune` to keep a search on this device or `search: Help` to force a title search. A category in the request narrows the providers. Follow-ups can reuse an earlier title. Up to 30 turns stay in memory until New chat, reload or exit.
- IMDb supplies movie metadata with Wikipedia as a fallback. Series use TVmaze, books use Open Library and YouTube titles come through Piped. Named links open approved sites in your browser. JustWatch US lists viewing options. The app does not open YouTube, load embedded advertisements, or fetch music, films or episodes. External sites control their own advertising and availability.
- Audio and video play from user-supplied files. A matching artist or play request can start a local track. Scanned playable files use random identifiers, device and inode checks, media header checks and byte ranges. Select trusted folders. Media decoding depends on browser codec support.
- Downloading a public EPUB contacts Project Gutenberg. Books and reading progress live under `~/Library/Application Support/aLLMedia/Books/` on Mac and `~/.local/share/aLLMedia/Books/` on Linux. Saved audio and video live in the adjacent `Media/` folder. New chat leaves saved media and progress intact.

## Checks

```sh
npm test
cargo test --release -- --ignored --nocapture
cargo build --release
export CHROMIUM=/path/to/chromium
node scripts/check.mjs
node scripts/check-player.mjs
node scripts/check-saved.mjs
node scripts/check-drop.mjs
node scripts/check-reader.mjs
```

The ignored inference test and `scripts/check.mjs` require the installed model and sandbox. The checks cover catalog actions, local replies, playback controls, saved media, recursive folder drops and EPUB reading across restarts. They use mocked catalogs, silent audio and a generated EPUB. Pass a local EPUB path to `node scripts/check-reader.mjs` to exercise a real book with at least two readable sections.
