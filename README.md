# aLLMedia

Search a personal collection of books, films, TV series and music. Ask for “the movie Dune”, then “the book instead”. The app keeps the conversation in memory and can look up matching titles online. It plays supported audio and video from files you select.

**[Download the Mac app](https://github.com/guaka/aLLMedia/releases/tag/v0.1.2)** · [Mac user guide](MAC.md) · [Build and package from source](BUILD.md)

The Rust library handles local search, file access and model validation. The Svelte interface runs in a browser or a native macOS window. The development executable still uses the original name `media-finder`.

## Run

Use a trusted checkout on Linux with Node 24, npm, Rust 1.85+ and a C compiler. For local inference install curl, GNU coreutils, tar, util-linux and Bubblewrap with user namespaces enabled. No root privileges are needed to run the app.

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

The scanner uses filenames and extensions only. It skips hidden entries and symlinks, visits up to 24 directory levels and stops with an error above 50,000 entries. The first 100 matches are shown. Restart to rescan. Rebuild if you move the checkout because the local runtime location is fixed at build time.

## Trust boundaries

- Setup downloads [Qwen3 0.6B Q4_K_M](https://huggingface.co/unsloth/Qwen3-0.6B-GGUF) and [llama.cpp b13735](https://github.com/ggml-org/llama.cpp/releases/tag/b13735). It checks pinned SHA-256 digests before installation. Keep the checkout and ignored .local directory private and trusted. The app verifies the model at startup. It does not update itself.
- The inference subprocess receives just the prompt over stdin. On Apple Silicon the launcher tests a deny-by-default sandbox-exec policy with CPU and wall-clock limits. On Linux, Bubblewrap isolates networking and mounts a minimal runtime, model, grammar, system libraries and private process view. The Linux runner limits memory, time and generated tokens. Failure falls back to keyword search without retrying outside the sandbox.
- Rust accepts only a media category and title with words from the query. A user-selected category takes priority. Model errors can still omit words or pick a wrong category. Set MEDIA_FINDER_KEYWORDS_ONLY=1 before launching the server to disable inference.
- The browser uses a random per-run link, loopback binding, exact host and origin checks, a session header and a restrictive content security policy. Keep the link private. The session token stays in tab storage. Do not expose the port through a proxy. The service assumes a trusted local machine.
- Search online starts enabled for the sample library and disabled for personal folders. All media may send submitted terms to Wikipedia, TVmaze, Open Library and Piped. Named categories narrow the providers. Follow-ups can reuse an earlier title. Turn off online search before private requests. Up to 30 turns stay in memory until New chat, reload or exit.
- YouTube results contain text only. No embedded websites, remote scripts, advertising tags or remote images are loaded. Details, JustWatch US and Gutenberg actions open approved destinations in your browser. External sites control their own advertising and availability.
- Audio and video playback reads local files. The app supports explicit Listen and Watch actions. An artist or play request can start a matching local track. Scanned files are addressed by random per-file identifiers with device and inode checks, media header checks and byte ranges. Only select trusted folders. Media decoding depends on browser codec support.

## Checks

```sh
npm test
cargo test --release -- --ignored --nocapture
cargo build --release
export CHROMIUM=/path/to/chromium
node scripts/check.mjs
node scripts/check-player.mjs
```

The ignored inference test and `scripts/check.mjs` require the installed model and sandbox. The browser tests use sample results, mocked catalog responses and a temporary silent audio file.
