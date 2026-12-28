## Why

People want to read and play their own media on a phone or tablet without keeping a Mac online.

## What Changes

Add native Android and iOS apps for offline import, search, reading and playback. Share the filename classifier and tokenizer with the Mac app.

## Capabilities

### New Capabilities
- `mobile-library`: Manage and open private copies of selected media.

## Impact

Implementation branch: `feature/mobile-apps`. Imports use system pickers and consume local storage. Android grants a PDF viewer access to a selected PDF. No app network access, account, model downloads or automatic sync.
