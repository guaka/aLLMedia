## Why
Reading the entire selected model delays the first window, even for users who only need local keyword search.

## What Changes
Show the Mac window and enable keyword search before verifying the selected model on a worker. Optimize SHA-256 in development builds.

## Capabilities
### Modified Capabilities
- `model-settings`: Keep the library usable during startup model verification.

## Impact
Mac startup, model restoration and development build settings. No new file locations, downloads or network requests.
