# aLLMedia for Mac

This guide covers the **0.1.3 development build**. The [previous 0.1.2 release](https://github.com/guaka/aLLMedia/releases/tag/v0.1.2) has an older interface.

Unzip `aLLMedia-0.1.3-macOS.zip` and open `aLLMedia.app`. The app includes the interface and model. You can run it without installing Rust or Xcode. The universal build is signed ad hoc and has not been notarized. macOS may block it.

## Ask or search

Click the gear in the footer or press ⌘, to open local model settings. Switch between **All**, **Installed** and **Available**. During a download the footer shows the percentage, and Settings shows the transferred and total MB. The app verifies the file before activating the model.

- Try “Find the movie Dune”, then “the book instead”. Expand earlier results to revisit them.
- Try “Tell me about the first result” or “Recommend a science fiction book”. On Apple silicon, use **Settings…** (⌘,) to download or switch [local text models](README.md#local-models). Select keyword search to turn off inference. Intel Macs use keyword search and basic replies. Check the active model at the top of the window. Model answers can be wrong.
- Use the footer gear → **Search → Local only** to keep new searches on this Mac across chats and restarts. On upgrade, the setting stays on if any saved chat used it. For one local search type `local: Dune`. Use `search: Help` to treat “Help” as a title. Title searches normally send terms to online catalogs.
- **New Chat** (⌘T or ⌘N) opens another tab. Quit with ⌘Q to keep all open chats. ⌘W removes the selected chat. Drafts, result summaries and up to 30 turns per chat are saved as plain text in `~/Library/Application Support/aLLMedia/chats-v1.json`. Search again to refresh restored results.

Open **Settings → Modules** to choose which sources to search across all chats. Changes apply to new searches and persist across launches. Turning off Plex or Music Assistant keeps the saved connection and blocks new playback requests to that service. **Local only** pauses online searches without changing your switches.

Movie results can include a year and cast from IMDb, with Wikipedia as a fallback. If only Wikipedia is enabled for movies, searches go there directly. Series use TVmaze, books use Open Library and music uses YouTube titles via Piped. Named links open the indicated sites in your browser. **Where to watch** searches JustWatch US.

## Connect music services

Open **aLLMedia → Settings…** (⌘,). In **Plex**, choose **Sign in to Plex…**, approve access in your browser and choose your Plex server. In **Music Assistant**, click **Connect…**, choose a server under **Nearby** and sign in. **Use Token…** offers the same picker and accepts a token from your Music Assistant profile.

Opening the Plex tab checks the saved server for a music library unless **Local only** is on. Expand **Connection details** to copy the server address or change the connection. A failed check leaves your settings intact.

Enter `Aphex Twin plex` in the chat on the right to search just Plex. Exact artist and album matches show up to ten tracks from that artist or album. Click a playable song title or its play icon to listen. When chat suggests a group of tracks, you can also say `play the second one`.

In a reopened chat, clicking a Plex title or play icon repeats the original search on Plex to refresh playback access. If the title and artist no longer identify one result, search again to choose a track. Local only and the Plex module switch apply to this lookup.

Allow Local Network access if macOS asks. Verify the selected address before signing in. If the server is missing, click the refresh arrow or enter its address manually. Bonjour discovery works on the same local network.

On a trusted home network, you can enter just `homeassistant.local` or a local IP. This uses unencrypted HTTP. For HTTPS, enter the full server URL and port. The app saves tokens in an owner-only plain-text file on this Mac.

Search again after connecting. **Play** streams Plex tracks to your Mac or lets you choose a Music Assistant player. **Local only** skips both services. Use **Disconnect** in Settings to remove a saved connection.

## Internet Archive and BitTorrent

Try **Find the movie Big Buck Bunny**. Use **Internet Archive ↗** to review the item and its license. Select **Torrent…** to see transfer options. Check that you have permission to download and, separately, to share. Peers and trackers can see your IP address.

**Library → Torrents** opens a tab next to your chats. You can also drop a `.torrent` file or paste a magnet link in chat. Choose the built-in downloader or your default torrent app. Sharing in aLLMedia starts only if you select the upload checkbox. External clients have their own sharing settings.

Switch back to chat with ⌘W. An empty Torrents tab disappears when you leave it. During a transfer it stays available and shows progress. Leave the app running while downloading. The tab returns on launch if the library finds downloaded media. Use **Show in Finder** or search your local library. To disable Internet Archive searches, open **Settings → Modules**.

## Add and play your files

Choose **Add Files…** (⌘O) or drop files or folders onto the window. You can add more without clearing the conversation. These files stay available for the session. Use **Save to aLLMedia** on supported audio or video to keep a separate copy in the app after quitting. Saved files can be up to 16 GiB each and live under `~/Library/Application Support/aLLMedia/Media/`. Allow enough disk space for the copy. The app leaves the original in place and remembers where you stopped playing the saved copy.

Choose **Play** or **Watch**, or type “play the second one”, “pause”, “resume”, “next” or “what’s playing?”. Type `play yt <title>` to play a matching local track. YouTube results without a local match show metadata only. Use **Save a Copy…** to export local audio to a new file. AVKit handles playback using your Mac’s codecs.

## Read an EPUB

1. Search for a book. When Open Library identifies a public Project Gutenberg edition, choose **Download EPUB**. The app saves the book under `~/Library/Application Support/aLLMedia/Books/`. It stays available offline after restarting.
2. Choose **Read EPUB**. You can also drop your own EPUB into the window and read it directly.
3. Use **Prev**, **Next** or the chapter list to move around. Adjust the text size with **A−** and **A+**, or choose Paper, Sepia or Night. Close the reader window to return to the conversation.

The reader remembers the chapter, scroll position and display preferences on this device. Drop the same local EPUB again in a later session to resume. The reader supports unencrypted text EPUBs up to 32 MiB, with additional limits on expanded content. It displays text and headings, omits illustrations and publisher layouts, and does not run book scripts.

## Read a PDF

Drop an unlocked PDF up to 32 MiB into aLLMedia and choose **Read PDF**. Use **Prev** and **Next**, or enter a page number and press Return. Use **−** and **+** to zoom and **Fit** to show the whole page. Close the window or quit the app to save the current page locally. Reopening the same file resumes there.
