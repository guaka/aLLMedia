# aLLMedia for Mac

This guide covers the **0.1.3 development build**. The [previous 0.1.2 release](https://github.com/guaka/aLLMedia/releases/tag/v0.1.2) has an older interface.

Unzip `aLLMedia-0.1.3-macOS.zip` and open `aLLMedia.app`. The app includes the interface and model. You can run it without installing Rust or Xcode. The universal build is signed ad hoc and has not been notarized. macOS may block it.

## Ask or search

- Try “Find the movie Dune”, then “the book instead”. Expand earlier results to revisit them.
- Try “Tell me about the first result” or “Recommend a science fiction book”. On Apple silicon, use **Settings…** (⌘,) to download or switch [local text models](README.md#local-models). Select keyword search to turn off inference. Intel Macs use keyword search and basic replies. Check the active model at the top of the window. Model answers can be wrong.
- Select **Local only** or type `local: Dune` to search only this device. Use `search: Help` to treat a word like “Help” as a title. Title searches normally send terms to online catalogs. The app keeps up to 30 turns in memory. **New Chat** clears that history.

Movie results can include a year and cast from IMDb, with Wikipedia as a fallback. Series use TVmaze, books use Open Library and music uses YouTube titles via Piped. Named links open the indicated sites in your browser. **Where to watch** searches JustWatch US.

## Add and play your files

Choose **Add Files…** (⌘O) or drop files or folders onto the window. You can add more without clearing the conversation. These files stay available for the session. Use **Save to aLLMedia** on supported audio or video to keep a separate copy in the app after quitting. Saved files can be up to 16 GiB each and live under `~/Library/Application Support/aLLMedia/Media/`. Allow enough disk space for the copy. The app leaves the original in place and remembers where you stopped playing the saved copy.

Choose **Play** or **Watch**, or type “play the second one”, “pause”, “resume”, “next” or “what’s playing?”. An artist name can start a matching local track. YouTube results marked **Title only** have no audio available. A matching track can be played from your library. Use **Save a Copy…** to export local audio to a new file. Online music listings stay inside the app. aLLMedia does not open YouTube or fetch music, movies or episodes. AVKit handles playback using your Mac’s codecs.

## Read an EPUB

1. Search for a book. When Open Library identifies a public Project Gutenberg edition, choose **Download EPUB**. The app saves the book under `~/Library/Application Support/aLLMedia/Books/`. It stays available offline after restarting.
2. Choose **Read EPUB**. You can also drop your own EPUB into the window and read it directly.
3. Use **Prev**, **Next** or the chapter list to move around. Adjust the text size with **A−** and **A+**, or choose Paper, Sepia or Night. Close the reader window to return to the conversation.

The reader remembers the chapter, scroll position and display preferences on this device. Drop the same local EPUB again in a later session to resume. The reader supports unencrypted text EPUBs up to 32 MiB, with additional limits on expanded content. It displays text and headings, omits illustrations and publisher layouts, and does not run book scripts. PDFs can appear in the library but have no built-in reader.
