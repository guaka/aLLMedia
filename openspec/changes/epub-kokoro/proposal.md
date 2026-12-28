## Why

Readers want offline narration with selectable languages and local help installing optional features.

## What Changes

Add separate opt-in speech and phone assistant builds with user-installed model data.

## Capabilities

### New Capabilities
- `local-plugins`: Offline speech and app help.

## Impact

Branch `feature/epub-tts` depends on `feature/mobile-apps`. Build scripts fetch verified upstream dependencies. Apps use private model files and temporary speech audio.
