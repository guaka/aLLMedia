## ADDED Requirements

### Requirement: Search openly licensed Archive items
The app SHALL offer Internet Archive results with recognized Creative Commons or public domain labels and an indexed torrent.

#### Scenario: Private search
- **WHEN** a user searches in Local only mode
- **THEN** no Archive request is made

#### Scenario: Rights changed
- **WHEN** the current item has no recognized license or torrent
- **THEN** the app refuses to start the Archive transfer

### Requirement: Explicit transfer choice
The app SHALL let users review a selected Archive torrent, local torrent or magnet and choose a built-in transfer, external app or cancellation.

#### Scenario: Cancel before download
- **WHEN** a user dismisses a preview
- **THEN** no peer connection starts

#### Scenario: Download supported media
- **WHEN** a user confirms an authorized built-in download
- **THEN** the app shows progress, offers cancellation and adds completed supported files to the library

#### Scenario: Optional seeding
- **WHEN** a user opts into sharing
- **THEN** the client may upload until the user stops sharing or quits
