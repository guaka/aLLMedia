## Decisions
Append a single segment outside chat history. Reuse the transfer view and keep the player and footer visible. Use the existing startup scan to detect completed media.

## Risks / Trade-offs
Closing the tab returns to chat without cancelling a transfer. Transfers still require the app to stay open.
