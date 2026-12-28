## Why

Model filters describe download status. People connecting a music server need a separate place to find each service and its connection controls.

## What Changes

- Add top-level Models, Plex and Music Assistant tabs to Settings.
- Keep model filters in Models and retain connection state when switching tabs.

## Capabilities

### New Capabilities
- `settings-navigation`: Organize Settings by feature and service.

### Modified Capabilities
None. The existing model filters retain their meaning.

## Impact

Native Settings, connection controls, Mac guide and offline UI tests in [PR #16](https://github.com/guaka/aLLMedia/pull/16). This navigation change adds no network requests or saved credentials.
