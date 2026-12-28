## ADDED Requirements

### Requirement: Select online sources
Settings → Modules SHALL offer independent persistent switches for Plex, Music Assistant, YouTube, Internet Archive, Open Library, TVmaze, IMDb and Wikipedia.

#### Scenario: Disable a connected service
- **WHEN** a user disables Plex or Music Assistant
- **THEN** new searches and playback requests skip that service and its saved connection remains intact

#### Scenario: Movie fallback
- **WHEN** IMDb is disabled and Wikipedia is enabled
- **THEN** movie searches go directly to Wikipedia

#### Scenario: Local only
- **WHEN** Local only is turned on
- **THEN** all online searches are skipped without changing any module switches

#### Scenario: Restart
- **WHEN** a user disables YouTube and relaunches the application
- **THEN** YouTube stays disabled in every chat
