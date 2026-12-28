## Context
The existing synchronous library loader checks the entire model before AppKit starts.

## Goals / Non-Goals
Remove model I/O from the desktop launch path. Keep command-line folder indexing and the existing synchronous library API unchanged.

## Decisions
Use the existing model worker after the window opens. Serialize restoration with model changes. Hold the library lock only to install the verified selection. Keep the existing size and SHA-256 checks.

## Risks / Trade-offs
Early requests use keyword search. Display the selected model only after verification succeeds.
