## Context

Mobile imports are private files. Phone operating systems can terminate a background app.

## Decisions

Use the shared Rust module to store one small atomic JSON file per item under `.progress`. Compare inode, size and modification time before restoring. Use paragraph indices for EPUBs and milliseconds for playback. Native views and player services report progress.

## Risks / Trade-offs

A crash can lose the most recent playback interval. Filesystem changes can invalidate a saved position. PDF viewer state and cross-device synchronization are out of scope.
