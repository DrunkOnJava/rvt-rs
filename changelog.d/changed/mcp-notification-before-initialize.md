- **`rvt-rs-mcp` drops a notification sent before the first request.** With
  rmcp 3.12.1, a notification that arrives before `initialize` (or a
  `server/discover` probe) no longer ends the connection: the server keeps
  waiting for the first request, and a client that sends only a notification
  and closes stdin now exits with status 0, as one that closes at once does.
  It exited with status 1 before.
