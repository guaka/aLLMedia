# Model settings

## Purpose

Let people inspect, install and choose a local text model, or use keyword search.

## Requirements

### Requirement: Filter local models
The model catalog SHALL support All, Installed and Available filters and show release dates and download sizes for model files.

#### Scenario: Find a model to download
- **WHEN** a user selects Available
- **THEN** the catalog shows uninstalled models with their download sizes and release dates

#### Scenario: Find an installed model
- **WHEN** a user selects Installed
- **THEN** installed models and keyword search are available for selection

### Requirement: Verify model downloads
The app SHALL display download progress and verify the downloaded file size and SHA-256 digest before activation.

#### Scenario: Verification fails
- **WHEN** the received model fails verification
- **THEN** the active model remains unchanged and Settings displays an error
