## ADDED Requirements

### Requirement: Desktop panes
The desktop SHALL show results on the left and conversation and input on the right.

#### Scenario: Ask a follow-up
- **WHEN** a user asks a question about results
- **THEN** the reply appears in chat and the results remain on the left

### Requirement: Persistent search privacy
Settings → Search SHALL contain the only Local only checkbox, shared across chats and launches.

#### Scenario: Restore privacy
- **WHEN** Local only is enabled and a user opens another chat or restarts
- **THEN** new searches skip remote catalogs and music services

#### Scenario: Upgrade from per-chat settings
- **WHEN** any saved chat had Local only enabled
- **THEN** the shared preference starts enabled
