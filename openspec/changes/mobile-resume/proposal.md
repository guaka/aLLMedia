## Why

Reopening a long book or recording currently loses the user's place.

## What Changes

Persist mobile positions locally, share category definitions and exercise mobile builds in CI.

## Capabilities

### New Capabilities
- `mobile-resume`: Restore the current paragraph or playback time for imported copies.

## Impact

Branch `feature/mobile-apps`. Each app writes a private checkpoint beside the library. No network access or changes to original media.
