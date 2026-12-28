## ADDED Requirements

### Requirement: Explicit Plex scope
The app SHALL route Plex-only track searches exclusively to Plex when remote searches are permitted.

#### Scenario: Artist search
- **WHEN** a user enters “Aphex Twin plex” or follows an Aphex Twin search with “just Plex”
- **THEN** only Plex receives “Aphex Twin” and chat summarizes the outcome

#### Scenario: Local only
- **WHEN** Local only is on and the user requests Plex
- **THEN** no service is contacted and chat explains the setting

#### Scenario: Play a result
- **WHEN** the user says “play the second one” after two Plex tracks appear
- **THEN** the player requests the second Plex track
