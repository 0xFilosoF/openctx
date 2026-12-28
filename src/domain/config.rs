//! Parse workspace configuration and validate resource limits before scanning.

use {super::*, std::collections::BTreeSet};

/// Absolute byte ceiling for a packet, including when a token limit is active.
pub(crate) const MAX_BYTES: usize = 1 << 20;
/// Maximum size of the UTF-8 task text in bytes.
pub(crate) const TASK_LIMIT: usize = 64 << 10;

/// A versioned workspace configuration with bundle roots, query defaults and scan limits.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Config {
    /// Display name for policy diagnostics. Excluded from snapshot identity.
    #[serde(skip)]
    pub origin: Option<String>,
    pub schema: u32,
    pub bundles: Vec<Bundle>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub policies: Vec<PathPolicy>,
    #[serde(default)]
    pub selection: Selection,
    #[serde(default)]
    pub limits: Limits,
}

/// An alias for a root directory relative to the workspace.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bundle {
    pub alias: String,
    pub root: String,
}

impl Bundle {
    /// Convert a bundle-relative path into the workspace path used in citations.
    pub fn file(&self, local: &str) -> String {
        if self.root == "." {
            local.to_owned()
        } else {
            format!("{}/{local}", self.root)
        }
    }
}

/// Policy and budget defaults applied when a request omits a field.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Selection {
    pub max_bytes: usize,
    pub max_items: usize,
    pub link_depth: u8,
    pub min_trust: Trust,
    pub allow_drafts: bool,
    pub allow_stale: bool,
}

impl Default for Selection {
    fn default() -> Self {
        Self {
            max_bytes: 16384,
            max_items: 8,
            link_depth: 1,
            min_trust: Trust::Unverified,
            allow_drafts: false,
            allow_stale: false,
        }
    }
}

/// Resource ceilings for scanning, parsing and graph construction.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Limits {
    pub max_files: usize,
    pub max_file_bytes: usize,
    pub max_total_bytes: usize,
    pub max_frontmatter_bytes: usize,
    pub max_edges_per_concept: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            max_files: 20000,
            max_file_bytes: MAX_BYTES,
            max_total_bytes: 128 << 20,
            max_frontmatter_bytes: 65536,
            max_edges_per_concept: 128,
        }
    }
}

impl Config {
    /// Construct the implicit `local` bundle used by `--bundle`.
    pub fn single(root: String) -> Self {
        Self {
            origin: None,
            schema: 1,
            bundles: vec![Bundle {
                alias: "local".into(),
                root,
            }],
            policies: Vec::new(),
            selection: Selection::default(),
            limits: Limits::default(),
        }
    }

    /// Validate the schema, reject overlapping roots and bound the requested limits.
    /// Physical directory identities are checked separately during the scan.
    pub fn parse(text: &str) -> Result<Self> {
        let mut cfg: Self = toml::from_str(text).map_err(|e: toml::de::Error| {
            let pos = e.span().map_or(0, |s| s.start);
            let line = 1 + text
                .as_bytes()
                .iter()
                .take(pos)
                .filter(|&&b| b == b'\n')
                .count();
            let hint = if e.message().starts_with("unknown field") {
                format!("{}.", e.message().lines().next().unwrap_or_default())
            } else {
                "Check required fields, types and TOML syntax.".into()
            };
            Error::config(format!("Invalid configuration at line {line}. {hint}"))
        })?;
        if cfg.schema != 1 || cfg.bundles.is_empty() {
            return Err(Error::config(
                "Use schema = 1 and at least one [[bundles]] entry.",
            ));
        }
        let mut aliases = BTreeSet::new();
        let mut roots = BTreeSet::new();
        for bundle in &mut cfg.bundles {
            if !identifier(&bundle.alias) || !aliases.insert(bundle.alias.clone()) {
                return Err(Error::config(
                    "Use unique bundle aliases matching [a-z][a-z0-9-]{0,31}.",
                ));
            }
            bundle.root = normalize_root(&bundle.root)?;
            if !roots.insert(bundle.root.clone()) {
                return Err(Error::config("Bundle roots must be distinct."));
            }
        }
        for root in &roots {
            if (root == "." && roots.len() > 1)
                || root
                    .match_indices('/')
                    .any(|(i, _)| roots.contains(&root[..i]))
            {
                return Err(Error::config("Bundle roots must not overlap."));
            }
        }
        PathPolicy::validate(&mut cfg.policies)?;
        let s = &cfg.selection;
        if !(512..=MAX_BYTES).contains(&s.max_bytes)
            || !(1..=64).contains(&s.max_items)
            || s.link_depth > 1
        {
            return Err(Error::config(
                "Use max_bytes 512..1048576, max_items 1..64 and link_depth 0 or 1.",
            ));
        }
        let l = &cfg.limits;
        let ceiling = Limits::default();
        for (field, val, limit) in [
            ("max_files", l.max_files, ceiling.max_files),
            ("max_file_bytes", l.max_file_bytes, ceiling.max_file_bytes),
            (
                "max_total_bytes",
                l.max_total_bytes,
                ceiling.max_total_bytes,
            ),
            (
                "max_frontmatter_bytes",
                l.max_frontmatter_bytes,
                ceiling.max_frontmatter_bytes,
            ),
            (
                "max_edges_per_concept",
                l.max_edges_per_concept,
                ceiling.max_edges_per_concept,
            ),
        ] {
            if val > limit {
                return Err(Error::config(format!("Set {field} to at most {limit}.")));
            }
        }
        Ok(cfg)
    }
}

/// Canonicalize a configured relative root lexically, preserving `.` for the workspace.
pub(crate) fn normalize_root(raw: &str) -> Result<String> {
    if raw == "." || raw == "./" {
        return Ok(".".to_owned());
    }
    let root = raw.strip_prefix("./").unwrap_or(raw).trim_end_matches('/');
    if !relative(root) {
        return Err(Error::config(
            "Use a relative bundle directory inside the workspace.",
        ));
    }
    Ok(root.to_owned())
}
