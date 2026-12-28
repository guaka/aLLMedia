## ADDED Requirements

### Requirement: Nonblocking model restoration
The Mac app SHALL open its main window and allow keyword searches before completing model verification.

#### Scenario: Model verification in progress
- **WHEN** a user searches while startup verification is in progress
- **THEN** the library completes the search without waiting for the model or using unverified weights

#### Scenario: Verification succeeds
- **WHEN** the selected model passes verification
- **THEN** subsequent requests can use it without restarting the application

#### Scenario: Verification fails
- **WHEN** the selected model is missing or fails verification
- **THEN** keyword search remains available
