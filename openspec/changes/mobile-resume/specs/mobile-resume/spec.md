## ADDED Requirements

### Requirement: Resume an imported item
The mobile apps SHALL restore the most recent valid local checkpoint for each imported EPUB, audio file or video.

#### Scenario: Reopen a book
- **WHEN** a reader scrolls into a book, returns to the library and reopens it
- **THEN** the previously visible paragraph is in view

#### Scenario: Leave playback
- **WHEN** a listener leaves a partially played recording and opens it again
- **THEN** playback resumes at the stored time

#### Scenario: Finish playback
- **WHEN** playback reaches the end
- **THEN** the next playback starts at the beginning

#### Scenario: Invalid checkpoint
- **WHEN** an imported file changes or its checkpoint is unreadable
- **THEN** opening the item starts at the beginning

#### Scenario: Remove a copy
- **WHEN** the user removes an imported item
- **THEN** the app removes its checkpoint
