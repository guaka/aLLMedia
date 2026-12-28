## Why

People with large local collections need a browser and command-line interface on machines without a desktop session.

## What Changes

Package the local Rust index in a standalone read-only server and CLI. Include folder selection, search, byte-range playback and Docker instructions.

## Capabilities

### New Capabilities
- `nas-library`: Browse and stream local media from approved directories.

## Impact

Branch `feature/nas`. Adds an opt-in HTTP listener and reads configured media directories. No writes to the library or outbound service calls.
