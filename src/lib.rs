//! Task-scoped context selection for OKF bundles.
//!
//! The CLI and v1 wire formats are stable within the 0.1 series. The Rust API
//! is an integration surface for the binary, tests and benchmark harness.
mod adapters;
mod app;
mod cli;
mod domain;
mod eval;
mod index;
mod okf;
mod packet;
mod retrieval;
mod skill;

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
            && let Ok(ranked) = retrieval::rank(&index, &req, retrieval::Strategy::Full, false)
            && let Ok(result) = packet::pack(&index, &req, &ranked)
        {
            assert!(result.bytes.len() <= req.budget.limit);
            assert!(serde_json::from_str::<Value>(&result.bytes).is_ok());
        }
    }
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
