# Media Finder

See [Try Media Finder on a Mac](MAC.md) for the experimental macOS launcher and standalone sample preview. The Rust library exposes status and validated search independently of the HTTP server.

Read-only local search for books, movies, music and series. This first Linux x86-64 build uses a Rust loopback service, an embedded Svelte interface and an in-memory SQLite index. The model extracts a title and category. Rust does the matching.

## Run

Use a trusted checkout on Linux with Node 24, npm, Rust 1.85+ and a C compiler. For local inference install curl, GNU coreutils, tar, util-linux and Bubblewrap with user namespaces enabled. No root privileges are needed to run the app.

```sh
npm ci
./scripts/setup.sh
npm start
```

Open the full private link printed in the terminal on the same laptop. Try “Find the movie Dune” in the sample library. Switch off Qwen and search for “Dune” to see both the book and film. Stop the service with Ctrl+C. Skip setup for keyword-only use.

After building, start directly with your own folders. Supply only directories you want indexed. Repeat arguments as needed.

```sh
./target/release/media-finder book="$HOME/Books" movie="$HOME/Movies" music="$HOME/Music" series="$HOME/Shows"
```

The scanner uses filenames and extensions only. It skips hidden entries and symlinks, visits up to 24 directory levels and stops with an error above 50,000 entries. The first 100 matches are shown. Restart to rescan. Rebuild if you move the checkout because the local runtime location is fixed at build time.

## Trust boundaries

- Setup downloads [Qwen3 0.6B Q4_K_M](https://huggingface.co/unsloth/Qwen3-0.6B-GGUF) and [llama.cpp b13735](https://github.com/ggml-org/llama.cpp/releases/tag/b13735). It checks pinned SHA-256 digests before installation. Keep the checkout and ignored .local directory private and trusted. The app verifies the model at startup. It does not update itself.
- The inference subprocess receives just the prompt over stdin. On Apple Silicon the launcher tests a deny-by-default sandbox-exec policy with CPU and wall-clock limits. On Linux, Bubblewrap isolates networking and mounts a minimal runtime, model, grammar, system libraries and private process view. The Linux runner limits memory, time and generated tokens. Failure falls back to keyword search without retrying outside the sandbox.
- Rust accepts only a media category and title with words from the query. A user-selected category takes priority. Model errors can still omit words or pick a wrong category. Check the displayed interpretation and switch to literal search when needed.
- The browser uses a random per-run link, loopback binding, exact host and origin checks, a session header and a restrictive content security policy. Keep the link private. The session token stays in tab storage. Do not expose the port through a proxy. The service assumes a trusted local machine.
- No search logs, telemetry, remote providers, signing, automation, file opening, downloads or sharing. Filename indexing does not establish that a file is safe. Before adding any such actions, implement a separate permission boundary, explicit approval, content validation and isolation appropriate to that action.

## Checks

```sh
npm test
cargo test --release -- --ignored --nocapture
cargo build --release
CHROMIUM=/path/to/chromium node scripts/check.mjs
```

The second and fourth checks require the installed model and sandbox. The browser check uses sample records only.
