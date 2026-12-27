//! Resolve a wire request into validated inputs for retrieval and rendering.

use {super::*, std::collections::BTreeSet};

#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Default,
    Serialize,
    Deserialize,
    clap::ValueEnum,
)]
/// Verification levels ordered from unverified to human reviewed for threshold checks.
#[serde(rename_all = "kebab-case")]
pub(crate) enum Trust {
    #[default]
    Unverified,
    MachineConfirmed,
    HumanReviewed,
}

/// Packet serialization chosen before measuring the output budget.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Format {
    #[default]
    Md,
    Json,
}

/// Selecting a mode explicitly opts in to the v2 request and response.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Retrieval {
    Lexical,
    Semantic,
    Fallback,
}

/// Wire fields before defaults, path normalization and Git comparison are applied.
/// Optional fields preserve the distinction between omission and an explicit value.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Request {
    pub schema: String,
    #[serde(default, deserialize_with = "present_value")]
    pub retrieval: Option<Retrieval>,
    #[serde(default, deserialize_with = "present_value")]
    pub task: Option<String>,
    #[serde(default)]
    pub paths: Vec<String>,
    #[serde(default, deserialize_with = "present_value")]
    pub role: Option<String>,
    #[serde(default)]
    pub required: Vec<String>,
    #[serde(default)]
    pub only: Vec<String>,
    #[serde(default, deserialize_with = "present_value")]
    pub as_of: Option<String>,
    #[serde(default, deserialize_with = "present_value")]
    pub expect_snapshot: Option<String>,
    #[serde(default, deserialize_with = "present_value")]
    pub format: Option<Format>,
    #[serde(default, deserialize_with = "present_value")]
    pub min_trust: Option<Trust>,
    #[serde(default, deserialize_with = "present_value")]
    pub allow_stale: Option<bool>,
    #[serde(default, deserialize_with = "present_value")]
    pub allow_drafts: Option<bool>,
    #[serde(default, deserialize_with = "present_value")]
    pub link_depth: Option<u8>,
    #[serde(default, deserialize_with = "present_value")]
    pub max_items: Option<usize>,
    #[serde(default, deserialize_with = "present_value")]
    pub max_bytes: Option<usize>,
    #[serde(default, deserialize_with = "present_value")]
    pub budget: Option<usize>,
    #[serde(default, deserialize_with = "present_value")]
    pub tokenizer: Option<String>,
    #[serde(default, deserialize_with = "present_value")]
    pub explain: Option<bool>,
}

/// Eligibility rules shared by direct hits, redirects and required concepts.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Policy {
    pub min_trust: Trust,
    pub allow_stale: bool,
    pub allow_drafts: bool,
}

/// The maximum serialized output size in bytes or tokens.
#[derive(Clone, Copy, Debug, Serialize)]
pub(crate) struct Budget {
    pub unit: &'static str,
    pub limit: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tokenizer: Option<&'static str>,
}

/// A request with an evaluation instant, normalized paths and concrete selection policy.
#[derive(Debug)]
pub(crate) struct Resolved {
    pub retrieval: Option<Retrieval>,
    pub task: String,
    pub paths: BTreeSet<String>,
    pub role: Option<String>,
    pub required: BTreeSet<String>,
    pub only: BTreeSet<String>,
    pub as_of: OffsetDateTime,
    pub expect_snapshot: Option<String>,
    pub format: Format,
    pub policy: Policy,
    pub expand: bool,
    pub max_items: usize,
    pub budget: Budget,
    pub explain: bool,
    pub comparison: Option<Comparison>,
    pub delivery: Delivery,
}

impl Resolved {
    /// Check the requested bundle scope. An empty `only` set includes all aliases.
    pub fn includes(&self, alias: &str) -> bool {
        self.only.is_empty() || self.only.contains(alias)
    }

    /// Reject required IDs outside the selected aliases before ranking.
    pub fn check_scope(&self) -> Result<()> {
        for id in &self.required {
            let alias = id.split_once(':').map_or("", |(alias, _)| alias);
            if !self.includes(alias) {
                return Err(Error::required(
                    "Required ID is outside the requested scope.",
                ));
            }
        }
        Ok(())
    }

    /// Fail with `SNAPSHOT_MISMATCH` when a caller pinned a different knowledge snapshot.
    pub fn verify(&self, snapshot: &str) -> Result<()> {
        if self
            .expect_snapshot
            .as_deref()
            .is_some_and(|s| s != snapshot)
        {
            return Err(Error::new(
                6,
                "SNAPSHOT_MISMATCH",
                "Knowledge has changed. Refresh all affected packets.",
            ));
        }
        Ok(())
    }
}

/// Use the supplied clock only when the request omits its evaluation instant.
pub(crate) fn parse_time(value: Option<&str>, now: OffsetDateTime) -> Result<OffsetDateTime> {
    value.map_or(Ok(now), |s| {
        instant(s)
            .ok_or_else(|| Error::usage("Use an RFC 3339 instant with an explicit UTC offset."))
    })
}

impl Request {
    /// Start a CLI request with the current wire schema and no selection hints.
    pub fn new() -> Self {
        Self {
            schema: "request.v1".into(),
            ..Self::default()
        }
    }

    /// Validate the envelope before applying any CLI overrides.
    pub fn validate_version(&self) -> Result<()> {
        match (self.schema.as_str(), self.retrieval) {
            ("request.v1", None) | ("request.v2", Some(_)) => Ok(()),
            _ => Err(Error::usage(
                "Use request.v1 without retrieval or request.v2 with a retrieval mode.",
            )),
        }
    }

    /// Merge explicit and committed paths, apply workspace defaults and validate budgets.
    /// Token budgeting requires the optional feature and excludes a byte limit.
    pub fn resolve(
        self,
        cfg: &Config,
        now: OffsetDateTime,
        comparison: Option<Comparison>,
    ) -> Result<Resolved> {
        self.validate_version()?;
        let s = &cfg.selection;
        let mut paths = self
            .paths
            .iter()
            .map(|p| code_path(p))
            .collect::<Result<BTreeSet<_>>>()?;
        if let Some(range) = &comparison {
            paths.extend(range.paths.iter().cloned());
        }
        let task = self.task.unwrap_or_default();
        if task.len() > TASK_LIMIT {
            return Err(Error::usage("Task exceeds 64 KiB."));
        }
        if task.trim().is_empty() && paths.is_empty() && self.required.is_empty() {
            return Err(Error::usage("Supply a task, code path or required ID."));
        }
        if self.role.as_deref().is_some_and(|s| !identifier(s)) {
            return Err(Error::usage("Use a role matching [a-z][a-z0-9-]{0,31}."));
        }
        if self
            .only
            .iter()
            .any(|a| !cfg.bundles.iter().any(|b| b.alias == *a))
        {
            return Err(Error::usage("Unknown bundle in --only."));
        }
        if self.required.iter().any(|id| !qualified(id)) {
            return Err(Error::usage("Use qualified IDs such as local:rules/retry."));
        }
        if self.expect_snapshot.as_deref().is_some_and(|d| {
            d.len() != 64
                || !d
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        }) {
            return Err(Error::usage(
                "Expected 64 lowercase hexadecimal digits for the snapshot.",
            ));
        }
        let max_items = self.max_items.unwrap_or(s.max_items);
        let link_depth = self.link_depth.unwrap_or(s.link_depth);
        if !(1..=64).contains(&max_items) || link_depth > 1 {
            return Err(Error::usage("Use 1..64 items and link depth 0 or 1."));
        }
        let budget = match (self.budget, self.tokenizer.as_deref(), self.max_bytes) {
            (None, None, limit) => {
                let limit = limit.unwrap_or(s.max_bytes);
                if !(512..=MAX_BYTES).contains(&limit) {
                    return Err(Error::usage("Use --max-bytes 512..1048576."));
                }
                Budget {
                    unit: "bytes",
                    limit,
                    tokenizer: None,
                }
            }
            (Some(limit @ 128..=262144), Some("cl100k_base"), None) => {
                if !cfg!(feature = "tokenizer") {
                    return Err(Error::new(
                        2,
                        "TOKENIZER_UNAVAILABLE",
                        "Rebuild with --features tokenizer for token budgets.",
                    ));
                }
                Budget {
                    unit: "tokens",
                    limit,
                    tokenizer: Some("cl100k_base"),
                }
            }
            _ => {
                return Err(Error::usage(
                    "Use --budget 128..262144 with --tokenizer cl100k_base and omit --max-bytes.",
                ));
            }
        };
        Ok(Resolved {
            retrieval: self.retrieval,
            task,
            paths,
            role: self.role,
            required: self.required.into_iter().collect(),
            only: self.only.into_iter().collect(),
            as_of: parse_time(self.as_of.as_deref(), now)?,
            expect_snapshot: self.expect_snapshot,
            format: self.format.unwrap_or_default(),
            policy: Policy {
                min_trust: self.min_trust.unwrap_or(s.min_trust),
                allow_stale: self.allow_stale.unwrap_or(s.allow_stale),
                allow_drafts: self.allow_drafts.unwrap_or(s.allow_drafts),
            },
            expand: link_depth == 1,
            max_items,
            budget,
            explain: self.explain.unwrap_or_default(),
            comparison,
            delivery: Delivery::default(),
        })
    }
}

/// Reject explicit `null` while allowing omitted fields to select defaults.
/// The same rule applies to requests nested in evaluation cases.
fn present_value<'de, T: Deserialize<'de>, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}
