- **serde_json 1.0.157 (RUSTSEC-2026-0649, RUSTSEC-2026-0650,
  RUSTSEC-2026-0659).** The CLIs, the Python wheels, the viewer and
  `rvt-rs-mcp` build with serde_json 1.0.157 and serde 1.0.230, and the `rvt`
  and `rvt-rs-mcp` crates require serde_json 1.0.157 or later. 1.0.154 could
  overflow the stack parsing a deeply nested value, skipped validation when
  deserializing a `RawValue` from a map, and could produce an error message
  that is not UTF-8; the MCP server's requests, the viewer's bindings and
  `rvt-write`'s manifest are parsed with it. serde 1.0.229 was yanked.
