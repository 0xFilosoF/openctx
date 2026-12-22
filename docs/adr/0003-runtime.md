# 0003 · One Rust package and a small set of adapters

Accepted for the source preview.

Use Rust 2024, resolver 3 and a locked minimum Rust 1.94.0 build. The library owns retrieval, evidence and evaluation. The binary handles flags and output. A process per query fits the [initial synthetic benchmark](../evaluation.md). A daemon, an external OKF executable and build-time fetching would add deployment and trust boundaries. Keep the reference submodule out of the Cargo archive.

| Dependency | Purpose |
| --- | --- |
| clap | One parser definition also generates help and completion inputs |
| serde, serde_json, toml | Strict requests and configuration, structured results, canonical JSON |
| cap-std, cap-fs-ext, cap-tempfile | Directory handles, no-follow opens, adjacent temporary writes |
| saphyr-parser | Bounded YAML event processing with source locations |
| pulldown-cmark | CommonMark events, references, tables, footnotes and byte offsets |
| globset, percent-encoding | Case-sensitive code path patterns and single-pass segment decoding |
| unicode-normalization, libm | NFKC and reproducible natural logarithms |
| time | Offset-aware instants and UTC dates |
| sha2, hex | File and snapshot integrity |
| thiserror | Typed failures mapped to exit codes |
| wait-timeout | Bound explicit Git comparisons |
| tiktoken-rs | Optional offline ordinary-token encoding |

The implementation uses direct stderr statistics and a fixed 30-run measurement harness. Developer-only tools handle completion generation, JSON Schema validation, temporary fixtures, property testing, fuzzing and isolated Python comparisons. Runtime code has no network client or tracing backend.

Confirm a new dependency or MSRV with both feature sets, the locked minimum compiler, corpus metrics, licensing and an extracted-package install. Revert manifest, lockfile and consuming code together on failure. The first release baseline includes the [OKF pin](../../compat/okf.lock.toml). Record behavior-changing updates in a new decision.
