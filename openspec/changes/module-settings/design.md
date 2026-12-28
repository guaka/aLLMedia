## Decisions
Store disabled sources in user defaults, reusing SkipArchive. Filter requests before dispatch and check queued work again before starting. Keep Local only independent.

## Risks / Trade-offs
Previously displayed matches remain in chat history. Block new connected playback from old rows. Requests already sent can finish and existing playback continues.
