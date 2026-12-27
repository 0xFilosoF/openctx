# 0006 · Local MCP over stdio

Accepted for 0.2.0.

A client can start `openctx mcp` in a trusted project, or call the CLI
directly. The process opens no listening socket. It binds the resolved
workspace, configuration and minimum trust at startup. The host can raise the
floor with `--min-trust`. Restart after configuration changes. Each call
rescans the configured sources and evaluates freshness at the current instant.
Starting with `--as-of` pins both the evaluation instant and initial snapshot
for a handoff. A mismatch requires restarting and refreshing all affected
packets. Use immutable authorized roots when concurrent changes are possible.

Use the [Rust SDK](https://docs.rs/rmcp/3.17.0/rmcp/) at 3.17.0 with its server
and stdio features and a Tokio current-thread runtime. The SDK implements
[version negotiation](https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning),
[framing](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/stdio)
and [tool responses](https://modelcontextprotocol.io/specification/2026-07-28/server/tools).
Maintaining a second JSON-RPC parser would duplicate negotiation and
cancellation handling. The default executable ships the adapter without HTTP
transports, authorization plugins or model downloads.

| Tool | Accepted arguments |
| --- | --- |
| `openctx_pack` | `task`, `paths`, `role`, `required`, `max_bytes`, `max_items`, `expect_snapshot` and `budget` on tokenizer builds |
| `openctx_search` | `query`, `paths`, `role`, `limit` (1–50) |
| `openctx_get` | `id`, `expect_snapshot` |
| `openctx_impact` | Explicit nonempty `paths` |

The server accepts 128 KiB per frame, at most 128 paths, 64 explicit IDs,
64 KiB of task text and 256 KiB of result data. Token budgets use
`cl100k_base` with at most 65,536 tokens. Unknown fields fail closed. No
tool accepts Git revisions, a configuration override, an audit mode or
permission to execute anything. Only eligible rules appear in impact results.
Keep roots separated by audience. Tool arguments cannot authorize access.

Two blocking scans may run concurrently. The caller gets an explicit error
after 15 seconds. Cancellation discards the reply. A scan already in progress
keeps its slot until completion. The configured scan and graph limits still
apply. Unparseable JSON is discarded by the SDK. Invalid message shapes and
oversized requests with a recognizable ID receive protocol errors. Tool
failures include `isError` and a sanitized structured `error.v1`.

The synthetic delivery request with one path `src/delivery/send.rs` at
`2026-12-01T00:00:00Z` used 775 bytes including LF. On Linux, request ID 3,
the SDK's text copy and protocol fields added 986 bytes after legacy
`initialize` (2025-06-18 and 2025-11-25) and 1,010 bytes after modern
`server/discover` (2026-07-28). The packet budget counts the canonical
evidence. Envelope overhead varies with escaping, IDs and revision. The
protocol tests compare structured evidence with the CLI, including on
concurrent sessions. Client behavior is measured separately.

To roll back, disconnect the server in the client and invoke `openctx pack`
directly. The adapter does not store a session or change the bundle.
