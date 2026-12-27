//! Prepare human documentation from reviewed OKF excerpts without contacting a publisher.

pub(crate) mod draft;
pub(crate) mod plan;
pub(crate) mod reconcile;

use {
    crate::domain::*,
    serde::{Deserialize, Serialize},
    std::collections::{BTreeMap, BTreeSet},
};

/// Hash a canonical JSON value including the standard final newline.
fn digest(value: &impl Serialize) -> String {
    sha256(json_line(value))
}

fn hash(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

fn label(value: &str) -> bool {
    !value.trim().is_empty() && value.len() <= 1024 && !value.chars().any(char::is_control)
}

fn locale(value: &str) -> bool {
    (2..=32).contains(&value.len())
        && value
            .split('-')
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric()))
}

/// Source and claim ranges use inclusive, one-based line numbers.
type Lines = [usize; 2];
fn contains(outer: Lines, inner: Lines) -> bool {
    outer[0] > 0 && outer[0] <= inner[0] && inner[0] <= inner[1] && inner[1] <= outer[1]
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Owner {
    Generated,
    Editor,
}

/// Stable page key within a publisher. The route can change only through explicit relocation.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Key {
    pub id: String,
    pub locale: String,
}
