## Context
Plex returns artists, albums and tracks in separate search groups. Track matches alone can be unrelated to an exact artist.

## Decisions
Use the existing provider on a background worker to check music library access. Ignore stale checks. Use numeric metadata IDs with fixed endpoints and cap expansion at ten tracks.

## Risks / Trade-offs
Local only suppresses automatic checks. A successful library check does not guarantee codec support. An opt-in test checks AVPlayer readiness without starting playback.
