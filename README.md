# aLLMedia

[Android and iOS development builds](mobile/README.md) support offline libraries, reading and playback.

Feature requirements live in [OpenSpec](openspec/README.md). Contributors can use the [OpenSpec CLI](https://openspec.dev/) to propose and validate changes.

**0.1.3 development build** · [Mac guide](MAC.md) · [Build and test](BUILD.md) · [Previous 0.1.2 release](https://github.com/guaka/aLLMedia/releases/tag/v0.1.2)

aLLMedia is a native Mac app for books, films, TV series and music. Rust handles library indexing, chat commands, online catalogs, local inference and saved media. AppKit draws the window and EPUB reader. AVKit plays files from your Mac. Everything runs in one desktop app without a web view or local HTTP server.

## Built-in integrations

| Capability | Mac | Android and iOS |
|---|---|---|
| Local files | Library folders and dropped files | Private copies from the system picker |
| EPUB | Native reader with progress | Shared Rust text reader with progress |
| PDF | Native reader | Android viewer handoff, iOS PDFKit |
| Plex | Music search and streaming | Unavailable |
| Music Assistant | Music search and remote queues, including configured services such as Spotify | Unavailable |
| YouTube via Piped | Music title metadata only | Unavailable |
| Book discovery | Open Library and eligible Project Gutenberg EPUB downloads | Unavailable |
| Film and TV discovery | IMDb, Wikipedia fallback, TVmaze and JustWatch links | Unavailable |
| Internet Archive and BitTorrent | Search, download and optional sharing | Unavailable |

[Optional plugins](plugins/README.md) add offline Kokoro EPUB speech and a phone assistant. These features are enabled at build time.

## Run on macOS

Open the packaged **aLLMedia.app** or build from a trusted checkout with the Xcode Command Line Tools and Rust 1.91+.

```sh
cargo run --locked --release
```

You can also double-click **Start aLLMedia.command**. The executable keeps its original development name, `media-finder`. A clean source build starts in keyword mode. The packaged app includes Qwen3 and llama.cpp. Intel Macs use keyword search. To disable model installation and inference, run `MEDIA_FINDER_KEYWORDS_ONLY=1 cargo run --locked --release`.

### Local models

The Mac app starts with keyword search while it verifies the selected model in the background. The footer shows the model name once verification succeeds. If verification fails, keyword search stays available.

On Apple silicon, open **Settings…** (⌘,) and select **Download & Use**. You can switch back to keyword search, reuse an installed model or remove an inactive download. The app remembers your choice. All models use an 8,192-token window for text, including the instructions, recent context and reply. The app sends only short excerpts of the conversation and results to the model. Image and audio input are unsupported.

The footer shows the selected model. Settings lists 16 models newest first. Downloads are optional. Larger files need additional memory for inference, and CPU-only generation may time out. Start with a smaller model for fast searches.

| Model | Download | Source |
|---|---:|---|
| MiniCPM5 15B A2.5B | 9.12 GB | [OpenBMB](https://huggingface.co/openbmb/MiniCPM5-15B-A2.5B-GGUF) |
| Nemotron 3.5 Bolt E4B | 5.06 GB | [Unsloth](https://huggingface.co/unsloth/NVIDIA-Nemotron-3.5-Bolt-E4B-GGUF) |
| MiniCPM5 2B | 1.66 GB | [Mungert](https://huggingface.co/Mungert/MiniCPM5-2B-GGUF) |
| MiniCPM5 1B | 848 MB | [Mungert](https://huggingface.co/Mungert/MiniCPM5-1B-GGUF) |
| LFM 2.5 2.6B | 1.67 GB | [Liquid AI](https://huggingface.co/LiquidAI/LFM2.5-2.6B-GGUF) |
| LFM 2.5 8B A1B | 5.16 GB | [Liquid AI](https://huggingface.co/LiquidAI/LFM2.5-8B-A1B-GGUF) |
| LFM 2.5 1.2B Instruct | 731 MB | [Liquid AI](https://huggingface.co/LiquidAI/LFM2.5-1.2B-Instruct-GGUF) |
| Gemma 4 E2B | 3.11 GB | [Unsloth](https://huggingface.co/unsloth/gemma-4-E2B-it-GGUF) |
| Gemma 4 E4B | 4.98 GB | [Unsloth](https://huggingface.co/unsloth/gemma-4-E4B-it-GGUF) |
| Qwen3.5 2B | 1.28 GB | [Unsloth](https://huggingface.co/unsloth/Qwen3.5-2B-GGUF) |
| Qwen3.5 4B | 2.74 GB | [Unsloth](https://huggingface.co/unsloth/Qwen3.5-4B-GGUF) |
| Qwen3.5 9B | 5.68 GB | [Unsloth](https://huggingface.co/unsloth/Qwen3.5-9B-GGUF) |
| Qwen3 0.6B | 397 MB | [Unsloth](https://huggingface.co/unsloth/Qwen3-0.6B-GGUF) |
| LFM 2.5 350M | 229 MB | [Liquid AI](https://huggingface.co/LiquidAI/LFM2.5-350M-GGUF) |
| Qwen3.5 0.8B | 533 MB | [Unsloth](https://huggingface.co/unsloth/Qwen3.5-0.8B-GGUF) |
| LFM3 1.7B | 982 MB | [Mungert](https://huggingface.co/Mungert/LFM3-1.7B-GGUF) |

Model downloads come from Hugging Face and live in `~/Library/Application Support/aLLMedia/Models/`. A source build also fetches the pinned llama.cpp runtime from GitHub if missing. The packaged model stays in the app bundle.

## Run on a NAS

The [CLI and web interface](nas/README.md) serve read-only media folders on Linux or macOS.

## Try it

- Click **Add Files…** or drag files or folders into the window. Try “Find the movie Dune”, “the book instead” and “Tell me about the first result”.
- Turn on **Settings → Search → Local only** for all chats, or type `local: Dune` for one search. Use `search: Help` to search for a title that looks like a command.
- Play a local file or try “play the second one”, “pause”, “resume” and “what’s playing?”. **Save to aLLMedia** keeps a separate copy of supported audio or video up to 16 GiB. Playback progress for saved copies stays on your Mac.
- **Download EPUB** saves eligible Project Gutenberg editions. **Read EPUB** opens a saved or dropped book with chapter navigation, adjustable text, themes and local progress. The text reader accepts unencrypted EPUBs up to 32 MiB with limits on expanded text.
- **Read PDF** opens an unlocked local PDF up to 32 MiB with page navigation, zoom and local page resume.

To index specific folders at startup, pass one or more category assignments.

```sh
cargo run --locked --release -- book="$HOME/Books" movie="$HOME/Movies" music="$HOME/Music" series="$HOME/Shows"
```

## Music Assistant and Plex

Try `Aphex Twin plex`, `search Plex for Aphex Twin`, or `just Plex` after a search. These requests search only Plex tracks. Choose **Play** on the left or say `play the second one` in the chat on the right. Local only takes precedence.

Open **Settings** (⌘,). Each connection is checked before saving and takes effect immediately on new searches. **Disconnect** removes the saved connection from this Mac.

- **Plex → Sign in to Plex…** opens Plex in your browser. Approve access, then choose a server in aLLMedia. The app tries secure local, remote and relay connections in that order. **Manual…** accepts a server and X-Plex-Token.
- **Music Assistant → Connect…** lets you select a nearby server and sign in with your Music Assistant username and password. Only the returned token is saved. For Home Assistant sign-in, choose **Use Token…** and paste an access token from Music Assistant’s profile settings. Both forms browse `_mass._tcp` via Bonjour for eight seconds. Verify the address before connecting. Refresh to search again or enter a server address manually. WebRTC Remote IDs are unsupported.

Enter a hostname or IP such as `homeassistant.local` or `192.168.1.10` on a trusted LAN. The app fills in HTTP port 8095 for Music Assistant or 32400 for Plex. For encrypted connections, enter the complete HTTPS address, including any custom port. Omit paths like `/web`.

Search for a song or artist and click **Play** in the service’s results:

- **Music Assistant** lists available player queues. Pick a player to start the track there. The access token needs library read, queue read and queue control permissions. Use Music Assistant for subsequent remote controls. Spotify can be searched through Music Assistant if configured there.
- **Plex** streams the original audio track to the Mac. Playback depends on macOS codec support. No transcoding is requested.

Both services are optional. Music and all-category searches send the term to each connected service and the usual online catalogs. **Local only** skips both. The settings file `~/Library/Application Support/aLLMedia/providers.json` stores tokens in plain text with owner-only permissions. Use trusted servers and prefer HTTPS. HTTP exposes credentials on the network; Plex playback URLs also include the token, which can appear in server logs.

Source builds can use radio-guaka’s environment variables: `MUSIC_ASSISTANT_BASE_URL` with `MUSIC_ASSISTANT_TOKEN`, and `PLEX_BASE_URL` with `PLEX_TOKEN`. Setting a base URL in the environment overrides that service’s entire saved configuration.

To add a music service, implement `Provider` in `src/providers/` and register it in `Providers::load`. Return tracks and either a stream, a list of playback targets, or confirmation of remote playback. The app builds the result groups and playback controls from these responses. New adapters require a rebuild.

## Internet Archive and BitTorrent

Online searches include Internet Archive items indexed with an Archive torrent and a Creative Commons or public domain label. Click **Internet Archive ↗** to check the source, attribution and rights, then **Torrent…** to review. Labels are uploader metadata, not proof of permission. Only download or redistribute files you have rights to use. Disable the catalog in **Settings → Modules** or use **Local only**.

Drop a single `.torrent` file, paste a magnet link in chat, or open **Library → Torrents**. Choose **Download in aLLMedia** or **Open in Default App**. No swarm is contacted during search or preview. Built-in transfers use peers, trackers and DHT, which can expose your IP and the torrent identifier. Uploading media requires selecting the sharing checkbox each time. External clients have their own upload rules.

The built-in client handles one v1-compatible torrent at a time (up to 4 MiB of metadata, 2,048 files and 16 GiB total). It selects supported media, PDF and EPUB files. Downloads depend on available peers. Use **Cancel Download**, **Stop Seeding** or **Show in Finder** in the Torrents tab. Completed files stay under `~/Library/Application Support/aLLMedia/Torrents/`, alongside copies of torrent files handed to external apps. Interrupted downloads do not resume.

## Privacy and storage

The scanner uses filenames and extensions. It skips hidden entries and symlinks, goes up to 24 directory levels deep and limits a scan to 50,000 entries. The app shows up to 100 local matches. Open only folders you trust. Playback depends on your Mac’s codecs. Saved books, media and progress live under `~/Library/Application Support/aLLMedia/`.

Each chat has its own tab. Open **New Chat** with ⌘T or ⌘N, switch with ⌘[ or ⌘], and remove a chat with ⌘W. Quit with ⌘Q to restore open chats next time. Drafts, recent results and up to 30 turns per chat are stored locally in plain text in `chats-v1.json`. **Library → Clear Current Chat** clears one conversation. Playback continues across tabs.

Title searches normally send the search term to online catalogs. The app uses IMDb with Wikipedia as a fallback, TVmaze, Open Library and music title metadata from Piped. A category narrows which providers are contacted. Linked results open in your default browser. JustWatch US lists viewing options. Music listings play only matching local tracks. No online audio or video is fetched.

The app keeps up to 30 turns in memory. A local reply can use recent messages and result summaries. Model output never issues commands or picks network destinations. On Apple Silicon, [Qwen3 0.6B Q4_K_M](https://huggingface.co/unsloth/Qwen3-0.6B-GGUF) runs with [llama.cpp b13735](https://github.com/ggml-org/llama.cpp/releases/tag/b13735). Setup checks pinned SHA-256 digests, and startup verifies the model. The runner restricts access with sandbox-exec and time limits. Failure falls back to keyword search. Keep the checkout and its ignored `.local` folder private and trusted.
