//! Opt-in discovery only. The caller resolves the snapshot, policy and requirements first.

#[cfg_attr(
    all(
        feature = "semantic",
        target_os = "linux",
        target_arch = "x86_64",
        target_env = "gnu"
    ),
    path = "offline.rs"
)]
mod store;

#[cfg(any(
    test,
    all(
        feature = "semantic",
        target_os = "linux",
        target_arch = "x86_64",
        target_env = "gnu"
    )
))]
mod passages;

#[cfg(any(
    all(test, target_os = "linux"),
    all(
        feature = "semantic",
        target_os = "linux",
        target_arch = "x86_64",
        target_env = "gnu"
    )
))]
mod cache;

#[cfg(test)]
mod tests;

pub(crate) use store::Store;
use {
    crate::{domain::*, index::Index},
    serde::Serialize,
    std::path::{Path, PathBuf},
};

const DIM: usize = 384;
const MAX_TOKENS: usize = 256;
const MAX_ROWS: usize = 8192;
const MODEL: &str = "ca456c06b3a9505ddfd9131408916dd79290368331e7d76bb621f1cba6bc8665";
const TOKENIZER: &str = "cfc8146abe2a0488e9e2a0c56de7952f7c11ab059eca145a0a727afce0db2865";
const RUNTIME: &str = "21901b1b02233484b80888c16f4f5473742f796bf5528d5d0c4073dbe9802001";
const MIN_SCORE: u64 = 840_000;
const THRESHOLD: &str = "e5-small-dev-v1";

/// One immutable profile binds the cache and wire provenance to the same parameters.
fn profile() -> Value {
    json!({
        "name":"intfloat/multilingual-e5-small",
        "revision":"614241f622f53c4eeff9890bdc4f31cfecc418b3",
        "model_sha256":MODEL,"tokenizer_sha256":TOKENIZER,"runtime_sha256":RUNTIME,
        "runtime":"onnxruntime-1.31.0-linux-x86_64-cpu","tokenizer":"sentencepiece-rust-0.1.1",
        "dimensions":DIM,"preprocessing":"e5-headings-mean-v1","max_tokens":MAX_TOKENS,
        "index_version":1,"max_passages":MAX_ROWS,
        "threshold_revision":THRESHOLD,"minimum_micros":MIN_SCORE
    })
}

fn fingerprint() -> String {
    sha256(json_line(&profile()))
}

/// Report the path actually taken. A lexical route never claims a loaded provider.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Route {
    mode: Retrieval,
    pub route: Retrieval,
    #[serde(skip_serializing_if = "Option::is_none")]
    provider_fingerprint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    threshold_revision: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    degraded_reason: Option<String>,
}

impl Route {
    pub fn lexical(mode: Retrieval) -> Self {
        Self {
            mode,
            route: Retrieval::Lexical,
            provider_fingerprint: None,
            threshold_revision: None,
            degraded_reason: None,
        }
    }

    /// An unavailable optional provider preserves the lexical outcome and names the reason.
    pub fn degraded(error: &Error) -> Self {
        let reason = error
            .details
            .as_ref()
            .and_then(|d| d["reason"].as_str())
            .unwrap_or("provider_unavailable");
        Self {
            degraded_reason: Some(reason.to_owned()),
            ..Self::lexical(Retrieval::Fallback)
        }
    }

    pub fn semantic(mode: Retrieval) -> Self {
        Self {
            mode,
            route: Retrieval::Semantic,
            provider_fingerprint: Some(fingerprint()),
            threshold_revision: Some(THRESHOLD),
            degraded_reason: None,
        }
    }
}

/// Half-open offsets into the original body and one-based inclusive file lines.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Support {
    pub body_bytes: [usize; 2],
    pub lines: [usize; 2],
    pub cosine_micros: u64,
}

/// Only independent optional documents may compete for passage matches.
pub(crate) trait Provider {
    fn discover(
        &self,
        index: &Index,
        text: &str,
        eligible: &[bool],
    ) -> Result<Vec<(usize, Support)>>;
}

fn unavailable(reason: &'static str, action: &'static str) -> Error {
    Error::new(2, "SEMANTIC_UNAVAILABLE", action).details(json!({"reason":reason}))
}
