## Why
A saved URL can look like a verified connection. Plex track searches also miss music when the server returns the artist or album separately.

## What Changes
Collapse connection details, verify saved Plex music access and expand exact artist and album matches.

## Capabilities
### New Capabilities
- `music-connections`: Compact service settings and verified Plex music access.

## Impact
The Plex tab requests library metadata from the configured server. Exact artist or album searches may make one extra metadata request. No additional credentials are stored.
