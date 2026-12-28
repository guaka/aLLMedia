## ADDED Requirements

### Requirement: Describe results in chat
Chat SHALL reflect playable provider matches when the local search has no results.

#### Scenario: An artist is on Plex
- **WHEN** a provider returns tracks by the requested artist after a local miss
- **THEN** chat names the artist, service and a track, and numbered playback selects from that group

#### Scenario: Search still running
- **WHEN** local search finds nothing and remote searches are still running
- **THEN** chat avoids reporting a final miss

### Requirement: Click a song title to play
Playable music results SHALL offer the same playback action on their title and icon.

#### Scenario: A user clicks a playable title
- **WHEN** the user clicks a song title once
- **THEN** playback follows the same path as the icon for that row

#### Scenario: A chat is restored
- **WHEN** a row contains display metadata alone and has no supported refresh action
- **THEN** its title is plain text and no play icon is offered

#### Scenario: Play from a restored Plex search
- **WHEN** a user clicks a restored Plex title or play icon with online Plex searches enabled
- **THEN** the app repeats the original query only on Plex and plays only a unique title and artist match
- **AND** opening the chat alone sends no query and saves no playback credentials
