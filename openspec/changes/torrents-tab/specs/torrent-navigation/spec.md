## ADDED Requirements

### Requirement: Show transfers on demand
The desktop SHALL offer one Torrents tab on demand and retain it while a transfer is active or downloaded media is available.

#### Scenario: Empty tab
- **WHEN** a user leaves an empty Torrents tab
- **THEN** it disappears and the chat draft remains intact

#### Scenario: Active transfer
- **WHEN** a user returns to chat while downloading or seeding
- **THEN** the tab stays available and the transfer continues

#### Scenario: Saved downloads
- **WHEN** startup indexes completed downloads
- **THEN** the tab appears without replacing the selected chat
