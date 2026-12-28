## Context

The desktop binary relies on filesystem tools and native Mac frameworks. The mobile apps need a small, portable subset.

## Goals / Non-Goals

Support libraries that fit on a device. Remote catalogs, inference and cross-device synchronization are outside this first offline build.

## Decisions

Use SwiftUI and Compose with AVKit and Media3 for playback. Compile shared Rust as a static library for Apple and JNI libraries for Android. Store one copy per filename, staged in the same directory to avoid displaying partial files. Parse bounded EPUB spine documents into paragraphs without executing markup.

## Risks / Trade-offs

Imports require free space. Device codecs vary. EPUB layout, images and DRM are unsupported. Android PDF reading requires a viewer.
