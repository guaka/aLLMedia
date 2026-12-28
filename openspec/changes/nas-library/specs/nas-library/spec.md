## ADDED Requirements

### Requirement: Read-only folder management
The CLI SHALL accept multiple directories and the web interface SHALL allow selection only within explicitly approved browse roots.

#### Scenario: Add and remove a folder
- **WHEN** a user selects an approved directory and removes it from the session
- **THEN** its items leave the index without modifying the source files

#### Scenario: Outside the allowed root
- **WHEN** a client supplies a parent path, a symlink or an absolute path in the folder picker
- **THEN** the server rejects the request

### Requirement: Local media browsing
The server SHALL provide a searchable browser interface with local playback by opaque identifiers and single byte ranges.

#### Scenario: Seek in a recording
- **WHEN** the browser requests a valid byte range for an indexed recording
- **THEN** the response contains the requested bytes with status 206

#### Scenario: Remote bind
- **WHEN** the operator attempts to serve on a non-loopback address without a password
- **THEN** startup fails before opening the listener
