## ADDED Requirements

### Requirement: Offline library
Both mobile apps SHALL copy selected supported files into private storage and support title search, category filtering and removal.

#### Scenario: Search after reopening
- **WHEN** a user imports `Sample.S01E02.mp4`, restarts offline, selects TV and searches for `sample`
- **THEN** the episode appears and can be selected for playback

#### Scenario: Duplicate import
- **WHEN** a second document has the same filename
- **THEN** the app reports a skipped import and preserves the existing copy

#### Scenario: Remove a copy
- **WHEN** the user removes an imported item
- **THEN** the original document remains in its source location

### Requirement: Read and play media
Both apps SHALL read supported EPUB text in spine order, open PDFs and play device-supported audio and video.

#### Scenario: Read a book
- **WHEN** the user opens a supported EPUB
- **THEN** the reader displays its paragraphs in publication order

#### Scenario: Listen in the background
- **WHEN** a user starts a supported track and switches apps
- **THEN** playback can continue in the background
