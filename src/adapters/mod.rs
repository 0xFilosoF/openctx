//! Access to the host filesystem and local Git history.
//!
//! The index consumes snapshots and the ranker consumes normalized paths.
//! Keeping I/O here lets both operate on the same inputs across requests.

pub(crate) mod fs;
pub(crate) mod git;
pub(crate) mod mcp;
