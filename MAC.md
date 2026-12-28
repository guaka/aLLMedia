# aLLMedia for Mac

This guide covers the **0.1.3 development build**. The [previous 0.1.2 release](https://github.com/guaka/aLLMedia/releases/tag/v0.1.2) has an older interface.

Unzip `aLLMedia-0.1.3-macOS.zip` and open `aLLMedia.app`. The app includes the interface and model. You can run it without installing Rust or Xcode. The universal build is signed ad hoc and has not been notarized or tested on Mac hardware. macOS may block it.

## Ask or search

- Try “Find the movie Dune”, then “the book instead”. Expand earlier results to revisit them.
- Try “Tell me about the first result” or “Recommend a science fiction book”. Qwen3 0.6B runs locally on Apple Silicon when the sandbox is available. Intel Macs use keyword search and basic replies. Check the model status below the input. Model answers can be wrong.
- Type `local: Dune` to search only this device. Use `search: Help` to treat a word like “Help” as a title. Title searches normally send terms to online catalogs. The app keeps up to 30 turns in memory. **New chat** clears that history.

Movie results can include a year and cast from IMDb, with Wikipedia as a fallback. Series use TVmaze, books use Open Library and music uses YouTube titles via Piped. Named links open the indicated sites in your browser. **Where to watch** searches JustWatch US.

## Add and play your files

Drop files or folders onto the window. You can add more without clearing the conversation. These files stay available for the session. Use **Save to aLLMedia** on supported audio or video to keep a separate copy in the app after quitting. Saved files can be up to 16 GiB each and live under `~/Library/Application Support/aLLMedia/Media/`. Allow enough disk space for the copy. The app leaves the original in place and remembers where you stopped playing the saved copy.

Choose **Play** or **Watch**, or type “play the second one”, “pause”, “resume”, “next” or “what’s playing?”. An artist name can start a matching local track. YouTube results marked **Title only** have no audio available. Play and download icons appear only when the title matches one track in your library. The download icon saves that track to aLLMedia or exports a copy of a saved track. Online music listings stay inside the app. aLLMedia does not open YouTube or fetch music, movies or episodes. Playback depends on your Mac’s codecs.

## Read an EPUB

1. Search for a book. When Open Library identifies a public Project Gutenberg edition, choose **Download EPUB**. The app saves the book under `~/Library/Application Support/aLLMedia/Books/`. It stays available offline after restarting.
2. Choose **Read EPUB**. You can also drop your own EPUB into the window and read it directly.
3. Use **Prev**, **Next** or the chapter list to move around. Adjust the text size with **A−** and **A+**, or choose Paper, Sepia or Night. **Back** returns to the conversation.

The reader remembers the chapter, scroll position and display preferences on this device. Drop the same local EPUB again in a later session to resume. The reader supports unencrypted text EPUBs up to 32 MiB, with additional limits on expanded content. It displays text and headings, omits illustrations and publisher layouts, and does not run book scripts. PDFs can appear in the library but have no built-in reader.

## HTML preview

The standalone HTML file can search some online catalogs, play dropped files and read dropped EPUBs. It uses Wikipedia for films and opens public books on Project Gutenberg. It has no local model, native IMDb lookup, in-app downloads or persistent media library. Reading progress depends on browser storage.
