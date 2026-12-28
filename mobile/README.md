# Mobile development builds

The Android and iOS clients import private copies of files selected in the system picker. Duplicate filenames are skipped. Remove deletes only the app copy. There is no app network client, automatic Mac sync, AI chat or catalog search in this version. The system picker may download a selected file from a cloud provider.

## Modules

| Responsibility | Shared source | Android | iOS |
|---|---|---|---|
| Classification, episode detection and search tokens | `../src/media.rs` (also desktop) | | |
| Categories, matching and dispatch | `core/src/lib.rs` | `MainActivity.kt` | `Library.swift` |
| Native calls | `core/src/bridge.rs` | `Core.kt` (JNI) | `Core.swift`, `Core.h` (C) |
| File import and private copies | | `Storage.kt` | `Storage.swift` |
| Book text and presentation | `core/src/epub.rs` | `Reader.kt` | `Reader.swift` |
| Resume positions | `core/src/progress.rs` | Reader and playback callbacks | Reader and player callbacks |
| Playback | | `Playback.kt` (Media3 service) | `Player.swift` (AVKit) |

`core` is one Rust crate. The native source files are grouped by responsibility within each app target. Android sources live under `android/app/src/main/java/org/allmedia/mobile/` and Swift sources under `ios/App/`. Android grants a PDF viewer temporary read access to the selected PDF. iOS uses PDFKit.

Run `cargo test --locked --manifest-path mobile/core/Cargo.toml` from the repository root.

### Resume behavior

The shared core stores a paragraph index for EPUBs or a millisecond offset for audio and video in the private `.progress` directory. Reopening an item restores its position. Finishing playback or deleting a copy clears the checkpoint. Replaced files and unreadable checkpoints start at the beginning. Positions stay on the device. PDF position depends on the viewer.

The reader supports unencrypted UTF-8 XHTML EPUBs up to 64 MiB with at most 2 MiB per XML document and 12 MiB of XML total. Images and styling are omitted. Playback depends on device codecs. Leaving the player stops playback; switching apps allows background audio.

## Android

Use Linux or macOS with JDK 17 or 21, Python 3, Rust 1.88 via rustup, and `ANDROID_HOME` pointing at an SDK with platform 35, build tools 34.0.0 and NDK 27.2.12479018. Set `ANDROID_NDK_HOME` to override the NDK path. From `mobile/android`:

```sh
rustup target add aarch64-linux-android x86_64-linux-android
./gradlew assembleDebug
./gradlew connectedDebugAndroidTest
```

The Gradle build compiles both Rust libraries. The APK is `app/build/outputs/apk/debug/app-debug.apk` for Android 8+ on arm64 and x86_64. Run UI tests on a disposable emulator with an empty library.

## iPhone and iPad

Use an Apple silicon Mac with Xcode 16+, XcodeGen, Python 3 and Rust 1.88 via rustup. From `mobile/ios`:

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
sh build-core.sh
xcodegen generate
xcodebuild test -scheme aLLMedia -destination 'platform=iOS Simulator,name=iPhone 16'
```

Choose an installed simulator. Re-run `sh build-core.sh` after Rust or fixture changes. For a device, open the generated project and select your development team and a unique bundle identifier. Minimum OS: iOS/iPadOS 17.

## Test coverage

`scripts/reader_fixtures.py` generates the same valid, entity-bearing and oversized books and expected paragraphs for the Mac native reader, Android Compose tests and iOS XCUITests. Both mobile suites seed files in app storage and exercise library filtering, search, removal, opening books and resuming a longer book. Android additionally imports a generated WAV via a content URI, checks duplicate handling, resumes audio and checks that completion clears progress. System picker interaction, physical device playback, background audio and PDF viewer handoff need manual checks.

The repository CI workflow runs the mobile Rust tests on Linux and separate Android emulator and iPhone simulator jobs. The jobs collect a debug APK and Android test results, plus the simulator app and Xcode test results. The simulator app cannot be installed on a physical iPhone.
