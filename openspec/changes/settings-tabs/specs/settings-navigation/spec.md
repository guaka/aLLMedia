## ADDED Requirements

### Requirement: Navigate by feature
Settings SHALL provide Models, Plex and Music Assistant as separate top-level tabs.

#### Scenario: Open Settings
- **WHEN** a user opens Settings for the first time
- **THEN** Models is selected and contains the All, Installed and Available filters

#### Scenario: Configure a music service
- **WHEN** a user selects Plex or Music Assistant
- **THEN** the selected service shows its connection status and controls without the other service's controls or model filters

### Requirement: Keep settings state across tab switches
Switching tabs SHALL preserve the model filter and in-progress connection state.

#### Scenario: A model refresh finishes in the background
- **WHEN** a model refresh finishes while Music Assistant is selected
- **THEN** Music Assistant remains selected and returning to Models restores the selected filter

#### Scenario: Return to Plex during sign-in
- **WHEN** the user switches away from Plex and back during sign-in
- **THEN** the existing sign-in attempt remains active
