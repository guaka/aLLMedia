# Try Media Finder on a Mac

Unzip the download. Open **Preview.html** in a browser to try keyword search with eight sample records. Search for Dune, then select Movies. This preview needs no installation or network and cannot access your library.

## Run the Rust app

The source bundle includes the compiled web interface. For the backend you need Xcode Command Line Tools (run `xcode-select --install` if missing) and Rust 1.85+ with Cargo from [rustup](https://rustup.rs/). No Node installation is needed for the bundle. This is a developer build, untested on macOS.

From Terminal in the extracted folder, run

```sh
sh "Start Media Finder.command"
```

The first build downloads Rust dependencies. On Apple Silicon the launcher also fetches and verifies about 415 MB of runtime and model data, then tests four sample queries in a restricted subprocess. No inference runs outside the sandbox. If the sandbox, model or self-test fails, or on Intel, the app uses keyword search. Open the full private link printed by the launcher in your browser. Try “Find the movie Dune” and check the results say Qwen. Press Ctrl+C in Terminal to stop.

To search your own filenames, supply only the folders you want indexed. For example, if both exist, run

```sh
sh "Start Media Finder.command" movie="$HOME/Movies" music="$HOME/Music"
```

The same syntax works for book and series. The app reads directory entries at startup, skips hidden names and symlinks, and never opens or changes media. The index disappears on exit. Keep the folder private. Leave macOS security controls enabled.
