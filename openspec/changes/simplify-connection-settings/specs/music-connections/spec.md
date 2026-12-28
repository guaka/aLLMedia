## ADDED Requirements

### Requirement: Compact connection settings
The app SHALL hide server addresses and setup actions for saved connections until details are expanded or a check fails.

#### Scenario: Review a saved service
- **WHEN** a user expands Connection details
- **THEN** the server address can be copied and connection controls are available

### Requirement: Verify Plex music access
The Plex tab SHALL check for an accessible music library before reporting Connected for a saved server.

#### Scenario: Access unavailable
- **WHEN** the server is unreachable or lacks music access
- **THEN** the tab explains the problem and retains the saved configuration

#### Scenario: Local only enabled
- **WHEN** a user opens the Plex tab in Local only mode
- **THEN** the tab identifies the setting and skips the check

### Requirement: Resolve exact artist and album matches
Plex search SHALL use the matching artist or album to find playable tracks.

#### Scenario: Artist match with unrelated tracks
- **WHEN** Plex returns an exact artist and loosely matching tracks
- **THEN** the app shows tracks from that artist when available
