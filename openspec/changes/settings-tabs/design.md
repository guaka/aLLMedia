## Context
The model list refreshes during model changes. Rebuilding the entire Settings window can interrupt connection setup.

## Goals / Non-Goals
Keep service controls independent. Leave authentication and playback protocols unchanged.

## Decisions
Use a persistent AppKit tab view with one page per service. Refresh only the Models page when model state changes. Keep the existing segmented control for filtering models.

## Risks / Trade-offs
Hidden pages can receive asynchronous updates. Exercise switching during a connection attempt and a model refresh in native tests.
