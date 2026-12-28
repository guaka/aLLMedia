# Optional offline plugins

The standard builds include no neural speech or mobile inference runtime. Provider code is linked at build time; only data packs can be installed from the reader. Apps never download models or send book or question text to a service. Build scripts need Python 3.12+, curl and network access to the pinned dependencies. Files are cached under `.local/`.

## Android

Follow `mobile/README.md`. From `mobile/android`, use `./gradlew -Pkokoro -Passistant assembleDebug`. Either flag can be omitted. The assistant build also needs CMake and Ninja. The first build compiles llama.cpp for both architectures.

## iPhone

From `mobile/ios` run `AM_KOKORO=1 AM_ASSISTANT=1 python3 plugins.py` with the prerequisites in `mobile/README.md`. Omit either variable to skip that plugin. Select a physical arm64 iPhone for the assistant build: the upstream llama XCFramework has no iOS simulator slice. Xcode resolves the sherpa-onnx Swift package for Kokoro.

## Voice packs

From the repository root run `python3 plugins/speech/prepare.py multi` for the shared multilingual model. Run `python3 plugins/speech/prepare.py pt` only for the extra European Portuguese model. Transfer `.local/speech/multi.amvoice` (154 MiB), then optionally `pt.amvoice` (311 MiB), to Files on the phone. Allow extra space for validation and extraction. Open an EPUB, choose **Kokoro → Import .amvoice**, then pick a voice and **Read aloud**. The voice menu also offers speed and removal. The Portugal model shares pronunciation data with the base pack. The mobile core checks the complete archive digest before extraction. No voice pack contains executable plugins.

The native engine renders one phrase at a time to private temporary WAV files. Leaving the reader stops speech. Highlighting and progress are paragraph-based. No lock-screen speech controls, continuous background guarantee, pronunciation editor or automatic language detection. Mac narration stops at chapter boundaries.

## Mac development build

Run `python3 plugins/speech/prepare.py mac install-multi` and optionally `python3 plugins/speech/prepare.py install-pt`. Then `AM_KOKORO=1 cargo run --release`. The development binary references `.local/speech` dylibs and is not a distributable app bundle. Select text in an EPUB to choose a starting paragraph. Quit before removing `~/Library/Application Support/aLLMedia/Kokoro/pt` or the whole `Kokoro` folder. Use `help plugins` for offline guidance.

## Assistant

**Help** opens the offline phone guide. Optionally import [Unsloth Qwen3 0.6B Q4_K_M](https://huggingface.co/unsloth/Qwen3-0.6B-GGUF/resolve/main/Qwen3-0.6B-Q4_K_M.gguf) (~397 MB) in an assistant build. Only the same verified file as desktop is accepted. Models run locally on CPU; a short answer may take time and may be inaccurate. Remove Qwen in Help. Each question is independent; no action is executed. No remote provider settings are imported.

## Sources and validation

Kokoro uses [sherpa-onnx 1.13.8](https://github.com/k2-fsa/sherpa-onnx/releases/tag/v1.13.8), the [multilingual int8 model](https://github.com/k2-fsa/sherpa-onnx/releases/tag/tts-models) and optional [European Portuguese conversion](https://github.com/buchwandler/kokoro-onnx-models/releases/tag/model-files-portuguese-eu-pt-v1.0-r3). These are separate from Bookstr. Review upstream notices including eSpeak NG licensing before redistributing binaries. The mobile assistant uses [llama.cpp b13735](https://github.com/ggml-org/llama.cpp/releases/tag/b13735). Do not commit generated binaries, models or temporary book audio.

Use `cargo test --manifest-path mobile/core/Cargo.toml --all-features`. `plugins/speech/test.c` exercises all voices with the sherpa C library and installed model folder. Android `PluginTest` additionally accepts an emulator-only `cache/fixture/` directory containing `multi.amvoice`, `pt.amvoice` and `model.gguf` in the debug app's private storage. It skips if absent.
