# aLLMedia

**0.1.3 development build** · [Mac guide](MAC.md) · [Build and test](BUILD.md) · [Previous 0.1.2 release](https://github.com/guaka/aLLMedia/releases/tag/v0.1.2)

aLLMedia is a native Mac app for books, films, TV series and music. Rust handles library indexing, chat commands, online catalogs, local inference and saved media. AppKit draws the window and EPUB reader. AVKit plays files from your Mac. Everything runs in one desktop app without a web view or local HTTP server.

## Run on macOS

Open the packaged **aLLMedia.app** or build from a trusted checkout with the Xcode Command Line Tools and Rust 1.85+.

```sh
cargo run --locked --release
```

You can also double-click **Start aLLMedia.command**. The executable keeps its original development name, `media-finder`. A clean source build starts in keyword mode. The packaged app includes Qwen3 and llama.cpp. Intel Macs use keyword search. To disable model installation and inference, run `MEDIA_FINDER_KEYWORDS_ONLY=1 cargo run --locked --release`.

### Local models

On Apple silicon, open **Settings…** (⌘,) and select **Download & Use**. You can switch back to keyword search, reuse an installed model or remove an inactive download. The app remembers your choice. All models use an 8,192-token window for text, including the instructions, recent context and reply. The app sends only short excerpts of the conversation and results to the model. Image and audio input are unsupported.

| Model | Download | Source |
|---|---:|---|
| Qwen3 0.6B | 397 MB | [Unsloth](https://huggingface.co/unsloth/Qwen3-0.6B-GGUF) |
| LFM 2.5 350M | 229 MB | [Liquid AI](https://huggingface.co/LiquidAI/LFM2.5-350M-GGUF) |
| Qwen3.5 0.8B | 533 MB | [Unsloth](https://huggingface.co/unsloth/Qwen3.5-0.8B-GGUF) |
| LFM3 1.7B | 982 MB | [Mungert](https://huggingface.co/Mungert/LFM3-1.7B-GGUF) |

Model downloads come from Hugging Face and live in `~/Library/Application Support/aLLMedia/Models/`. A source build also fetches the pinned llama.cpp runtime from GitHub if missing. The packaged model stays in the app bundle.

## Try it

- Click **Add Files…** or drag files or folders into the window. Try “Find the movie Dune”, “the book instead” and “Tell me about the first result”.
- Select **Local only** or type `local: Dune` to skip online catalogs. Use `search: Help` to search for a title that looks like a command.
- Play a local file or try “play the second one”, “pause”, “resume” and “what’s playing?”. **Save to aLLMedia** keeps a separate copy of supported audio or video up to 16 GiB. Playback progress for saved copies stays on your Mac.
- **Download EPUB** saves eligible Project Gutenberg editions. **Read EPUB** opens a saved or dropped book with chapter navigation, adjustable text, themes and local progress. The text reader accepts unencrypted EPUBs up to 32 MiB with limits on expanded text.

To index specific folders at startup, pass one or more category assignments.

```sh
cargo run --locked --release -- book="$HOME/Books" movie="$HOME/Movies" music="$HOME/Music" series="$HOME/Shows"
```

## Privacy and storage

The scanner uses filenames and extensions. It skips hidden entries and symlinks, goes up to 24 directory levels deep and limits a scan to 50,000 entries. The app shows up to 100 local matches. Open only folders you trust. Playback depends on your Mac’s codecs. Saved books, media and progress live under `~/Library/Application Support/aLLMedia/`. **New Chat** clears the conversation and stops playback. It leaves the library and progress intact.

Title searches normally send the search term to online catalogs. The app uses IMDb with Wikipedia as a fallback, TVmaze, Open Library and music title metadata from Piped. A category narrows which providers are contacted. Linked results open in your default browser. JustWatch US lists viewing options. Music listings play only matching local tracks. No online audio or video is fetched.

The app keeps up to 30 turns in memory. A local reply can use recent messages and result summaries. Model output never issues commands or picks network destinations. On Apple Silicon, [Qwen3 0.6B Q4_K_M](https://huggingface.co/unsloth/Qwen3-0.6B-GGUF) runs with [llama.cpp b13735](https://github.com/ggml-org/llama.cpp/releases/tag/b13735). Setup checks pinned SHA-256 digests, and startup verifies the model. The runner restricts access with sandbox-exec and time limits. Failure falls back to keyword search. Keep the checkout and its ignored `.local` folder private and trusted.
