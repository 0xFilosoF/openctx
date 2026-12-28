//! Translate normalized change paths into additional delivery obligations for pack.

use {
    super::*,
    globset::{GlobBuilder, GlobMatcher},
    std::collections::{BTreeMap, BTreeSet},
};

/// A workspace glob has the same restricted syntax in policy and in OKF metadata.
pub(crate) fn path_glob(pattern: &str) -> Option<GlobMatcher> {
    if pattern.len() > 256
        || !relative(pattern)
        || pattern.starts_with('!')
        || pattern.contains(['{', '}'])
    {
        return None;
    }
    GlobBuilder::new(pattern)
        .literal_separator(true)
        .backslash_escape(false)
        .build()
        .ok()
        .map(|g| g.compile_matcher())
}

/// Policy data contributes to the snapshot. Its compiled representation does not.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PathPolicy {
    pub id: String,
    pub paths: Vec<String>,
    pub require: Vec<String>,
    #[serde(default)]
    pub min_trust: Trust,
    #[serde(skip)]
    matchers: Vec<GlobMatcher>,
}

impl PathPolicy {
    /// Validate every policy even if the current request has no matching paths.
    pub fn validate(policies: &mut [Self]) -> Result<()> {
        let mut ids = BTreeSet::new();
        for policy in policies {
            if !identifier(&policy.id) || !ids.insert(&policy.id) {
                return Err(Error::config(
                    "Use unique policy IDs matching [a-z][a-z0-9-]{0,31}.",
                ));
            }
            if !(1..=64).contains(&policy.paths.len())
                || !(1..=64).contains(&policy.require.len())
                || policy.require.iter().any(|id| !qualified(id))
            {
                return Err(Error::config(
                    "Each policy needs 1..64 paths and 1..64 qualified IDs in require.",
                ));
            }
            policy.matchers = policy
                .paths
                .iter()
                .map(|pattern| {
                    path_glob(pattern).ok_or_else(|| {
                        Error::config(format!("Invalid path glob in policy {}.", policy.id))
                    })
                })
                .collect::<Result<_>>()?;
        }
        Ok(())
    }

    /// Pair each reviewed glob with its compiled matcher for drift checks.
    pub fn patterns(&self) -> impl Iterator<Item = (&String, &GlobMatcher)> {
        self.paths.iter().zip(&self.matchers)
    }

    pub fn matches(&self, path: &str) -> bool {
        self.matchers.iter().any(|g| g.is_match(path))
    }
}

/// Reasons for the effective roots, retained only when a policy matches.
#[derive(Clone, Default, Debug, Serialize)]
pub(crate) struct Delivery {
    pub matches: BTreeMap<String, BTreeSet<String>>,
    pub origins: BTreeMap<String, BTreeSet<String>>,
}

impl Delivery {
    /// A text hit or an explicitly requested ID cannot stand in for a path policy.
    pub(crate) fn check_expected(&self, expected: &[String]) -> Result<()> {
        if expected.iter().any(|id| !identifier(id)) {
            return Err(Error::usage(
                "Use policy IDs matching [a-z][a-z0-9-]{0,31} with --expect-policy.",
            ));
        }
        for id in expected {
            if !self.matches.contains_key(id) {
                return Err(Error::required(format!(
                    "Expected policy {id} did not match. Check the workspace configuration and exact paths."
                ))
                .details(json!({"unmatched_policy": id})));
            }
        }
        Ok(())
    }
}

impl Resolved {
    /// Apply only to delivery requests. Discovery and audit commands keep their own scope.
    pub(crate) fn with_policies(mut self, cfg: &Config) -> Self {
        for policy in &cfg.policies {
            let paths: BTreeSet<_> = self
                .paths
                .iter()
                .filter(|p| policy.matches(p))
                .cloned()
                .collect();
            if paths.is_empty() {
                continue;
            }
            if self.delivery.matches.is_empty() {
                for id in &self.required {
                    self.delivery
                        .origins
                        .entry(id.clone())
                        .or_default()
                        .insert("explicit".into());
                }
            }
            self.delivery.matches.insert(policy.id.clone(), paths);
            self.policy.min_trust = self
                .policy
                .min_trust
                .max(cfg.selection.min_trust)
                .max(policy.min_trust);
            for id in &policy.require {
                self.required.insert(id.clone());
                self.delivery
                    .origins
                    .entry(id.clone())
                    .or_default()
                    .insert(format!("policy:{}", policy.id));
            }
        }
        self
    }
}
