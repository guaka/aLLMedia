## Context

AppKit owns user interaction. Rust handles catalog validation and transfers on worker threads.

## Goals / Non-Goals

Allow one user-confirmed transfer at a time. No automatic peer activity, background daemon or file execution.

## Decisions

Use the Archive format and license indexes for discovery and recheck item metadata before use. Verify the advertised info hash. Use librqbit in a private staging directory. Publish supported media only once complete.

## Risks / Trade-offs

Uploader metadata cannot prove ownership. Show the source and require confirmation. Peers see network addresses. Upload requires explicit consent. Interrupted transfers do not resume.
