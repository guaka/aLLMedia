## ADDED Requirements

### Requirement: Optional offline narration
The EPUB reader SHALL support Kokoro when compiled with the plugin and installed voice data.

#### Scenario: No speech engine
- **WHEN** a reader uses the default build
- **THEN** reading works without an engine or models

#### Scenario: Listen to a book
- **WHEN** the reader selects an installed voice and Read aloud
- **THEN** narration advances by bounded phrases, marks the active paragraph and accepts pause, resume and stop

#### Scenario: Invalid pack
- **WHEN** a mobile user selects an unverified voice archive
- **THEN** it is rejected before extraction

### Requirement: Local setup help
Phone users SHALL have offline setup help with or without a local model.

#### Scenario: Missing voices
- **WHEN** a user asks about voices before installing a pack
- **THEN** the guide reports the local availability and setup steps

#### Scenario: Local question
- **WHEN** a user submits a question with the optional Qwen model installed
- **THEN** inference uses the typed question and app guidance without sending library contents or executing actions
