//! Select cited evidence from local Open Knowledge Format (OKF) 0.3 bundles.
//!
//! Use a [`Workspace`] to load Markdown once and answer multiple requests.
//! Each request can select concepts by task, changed paths or required IDs.
//! The resulting packet includes source locations and fits the requested budget.
//!
//! # Pack evidence for a code change
//!
//! This example uses the delivery workspace shipped with the crate. The path
//! matches the retry rule even without a text query.
//!
//! ```
//! use openctx::Workspace;
//! use std::path::Path;
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let workspace = Workspace::open(Path::new("examples/delivery"))?;
//! let packet = workspace.pack(r#"{
//!     "schema": "request.v1",
//!     "paths": ["src/delivery/send.rs"],
//!     "as_of": "2026-12-01T00:00:00Z",
//!     "format": "json"
//! }"#)?;
//! let evidence: serde_json::Value = serde_json::from_str(&packet)?;
//! assert_eq!(evidence["schema"], "packet.v1");
//! assert_eq!(evidence["items"][0]["id"], "local:rules/retry");
//! assert_eq!(evidence["items"][0]["lines"], serde_json::json!([7, 7]));
//! # Ok(())
//! # }
//! ```
//!
//! # Choosing an interface
//!
//! - [`Workspace::pack`] returns a packet or a structured [`Error`].
//! - [`command`] builds the CLI definition for help and shell completions.
//! - [`run`] executes a command using the process streams and returns its exit code.
//!
//! The [CLI](https://github.com/0xFilosoF/openctx/blob/main/docs/cli.md) and
//! [v1 wire formats](https://github.com/0xFilosoF/openctx/tree/main/schemas/v1)
//! retain their 0.1 input semantics. The Rust API serves the binary, tests and
//! benchmarks and may change between patch releases.
//!
//! # Cargo features
//!
//! The default build measures packets in UTF-8 bytes. Enable `tokenizer` to
//! request offline `cl100k_base` token budgets with [`Workspace::pack`].
//! The optional `semantic` feature supports local E5 retrieval with separately
//! provisioned assets and an explicit `request.v2` mode.
//!
//! # Exploring the implementation
//!
//! Run `cargo doc --no-deps --document-private-items --open` from a checkout
//! to browse the internal modules. Start with `app::Workspace::load` for the
//! scan and index build. Follow `app::Workspace::deliver` through `retrieval`
//! and `packet` to see how a request becomes cited evidence.
#![warn(missing_docs)]

mod adapters;
mod app;
mod cli;
mod domain;
mod eval;
mod index;
mod okf;
mod packet;
mod retrieval;
mod review;
mod semantic;
mod setup;
mod skill;
mod wiki;

pub use {
    app::Workspace,
    cli::{command, run},
    domain::Error,
};

#[cfg(fuzzing)]
#[doc(hidden)]
pub mod fuzzing {
    use {
        crate::{app, domain::*, index::Index, packet, retrieval},
        time::OffsetDateTime,
    };

    /// Exercise parsing, indexing and packing on a bounded synthetic source.
    pub fn document(input: &str) {
        if input.len() > TASK_LIMIT {
            return;
        }
        let mut req = Request::new();
        req.required.push("local:sample".into());
        req.format = Some(Format::Json);
        let config = Config::single("knowledge".into());
        let req = req
            .resolve(&config, OffsetDateTime::UNIX_EPOCH, None)
            .unwrap();
        let data = if input.starts_with("---") {
            input.into()
        } else {
            format!("---\ntype: Rule\n---\n{input}")
        };
        let source = Source {
            alias: "local".into(),
            path: "sample.md".into(),
            file: "knowledge/sample.md".into(),
            hash: sha256(&data),
            raw: data,
        };
        let snapshot = Snapshot {
            id: "0".repeat(64),
            files: vec![source],
            entries: [("local".into(), "sample.md".into())].into(),
        };
        if let Ok(index) = Index::build(snapshot, config)
            && let Ok(ranked) = retrieval::rank(
                &index,
                &req,
                retrieval::Strategy::Full,
                retrieval::Purpose::Packet,
                None,
            )
            && let Ok(result) = packet::pack(&index, &req, &ranked)
        {
            assert!(result.bytes.len() <= req.budget.limit);
            assert!(serde_json::from_str::<Value>(&result.bytes).is_ok());
        }
    }

    /// Exercise configuration parsing and request validation without filesystem access.
    pub fn request(input: &str) {
        if input.len() > TASK_LIMIT {
            return;
        }
        let _ = Config::parse(input);
        let _ = app::decode(input).and_then(|r| {
            r.resolve(
                &Config::single("knowledge".into()),
                OffsetDateTime::UNIX_EPOCH,
                None,
            )
        });
    }
}
