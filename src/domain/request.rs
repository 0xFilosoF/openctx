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
#[serde(rename_all = "kebab-case")]
pub(crate) enum Trust {
    #[default]
    Unverified,
    MachineConfirmed,
    HumanReviewed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Format {
    #[default]
    Md,
    Json,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Request {
    pub schema: String,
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

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Policy {
    pub min_trust: Trust,
    pub allow_stale: bool,
    pub allow_drafts: bool,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub(crate) struct Budget {
    pub unit: &'static str,
    pub limit: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tokenizer: Option<&'static str>,
}

#[derive(Debug)]
pub(crate) struct Resolved {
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
}

impl Resolved {
    pub fn includes(&self, alias: &str) -> bool {
        self.only.is_empty() || self.only.contains(alias)
    }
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

pub(crate) fn parse_time(value: Option<&str>, now: OffsetDateTime) -> Result<OffsetDateTime> {
    value.map_or(Ok(now), |s| {
        instant(s)
            .ok_or_else(|| Error::usage("Use an RFC 3339 instant with an explicit UTC offset."))
    })
}

impl Request {
    pub fn new() -> Self {
        Self {
            schema: "request.v1".into(),
            ..Self::default()
        }
    }
    pub fn resolve(
        self,
        cfg: &Config,
        now: OffsetDateTime,
        comparison: Option<Comparison>,
    ) -> Result<Resolved> {
        if self.schema != "request.v1" {
            return Err(Error::usage("Expected a request.v1 object."));
        }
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
        })
    }
}

// Missing fields select defaults. An explicitly supplied null is not a value
// of any request.v1 field, including requests nested in evaluation cases.
fn present_value<'de, T: Deserialize<'de>, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}
