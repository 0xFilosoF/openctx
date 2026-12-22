//! Build search and graph lookups from a parsed OKF corpus.
//!
//! Concepts are sorted by qualified ID before assigning numeric positions.
//! Those positions are local to one index and determine how score ties break.

use {
    crate::{
        domain::*,
        okf::{self, Concept},
    },
    std::collections::{BTreeMap, BTreeSet},
    unicode_normalization::UnicodeNormalization,
};

/// Apply Unicode NFKC, split on punctuation and case boundaries, then lowercase.
/// The same tokenizer processes indexed fields, queries and excerpt candidates.
pub(crate) fn words(text: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut word = String::new();
    let mut chars = text.nfkc().peekable();
    let mut lower = false;
    while let Some(c) = chars.next() {
        if !word.is_empty()
            && (!c.is_alphanumeric()
                || (c.is_uppercase() && (lower || chars.peek().is_some_and(|c| c.is_lowercase()))))
        {
            result.push(std::mem::take(&mut word));
        }
        if c.is_alphanumeric() {
            word.extend(c.to_lowercase());
        }
        lower = c.is_lowercase() || c.is_numeric();
    }
    if !word.is_empty() {
        result.push(word)
    }
    result
}

/// Lookup tables and diagnostics shared across requests on one snapshot.
pub(crate) struct Index {
    pub snapshot: String,
    pub config: Config,
    pub markdown_files: BTreeSet<String>,
    /// Concepts in qualified ID order. All numeric document references index this vector.
    pub docs: Vec<Concept>,
    pub ids: BTreeMap<String, usize>,
    pub bundles: BTreeMap<String, Value>,
    /// For each normalized term, pairs of document position and term frequency.
    pub postings: BTreeMap<String, Vec<(usize, u32)>>,
    /// Normalized identifiers, titles and tags for whole-field matches.
    pub exact: BTreeMap<String, Vec<usize>>,
    /// Indexed term counts used to normalize lexical scores.
    pub lengths: Vec<usize>,
    /// Incoming concept references used to report the impact of a changed rule.
    pub reverse: Vec<Vec<usize>>,
    pub findings: Vec<Diagnostic>,
}
impl Index {
    /// Parse the snapshot, resolve local references and build the inverted index.
    /// Keep unresolved requirements as findings so the packer can reject incomplete groups.
    pub fn build(snapshot: Snapshot, config: Config) -> Result<Self> {
        let mut corpus = okf::read(&snapshot, &config.limits)?;
        corpus.docs.sort_by(|a, b| a.id.cmp(&b.id));
        let ids: BTreeMap<_, _> = corpus
            .docs
            .iter()
            .enumerate()
            .map(|(i, d)| (d.id.clone(), i))
            .collect();
        let mut postings = BTreeMap::<String, Vec<(usize, u32)>>::new();
        let mut exact = BTreeMap::<String, Vec<usize>>::new();
        let mut lengths = Vec::with_capacity(ids.len());
        let mut reverse = vec![Vec::new(); ids.len()];
        for (i, d) in corpus.docs.iter_mut().enumerate() {
            d.edges.retain(|id| ids.contains_key(id));
            for target in &d.edges {
                reverse[ids[target]].push(i)
            }
            if d.requires.iter().any(|id| !ids.contains_key(id)) {
                d.invalid_requires = true;
                let warning = Diagnostic::new(
                    &d.file,
                    2,
                    "INVALID_REQUIREMENT",
                    "policy",
                    "Required target is not a concept.",
                );
                corpus.findings.push(warning.clone());
                d.warnings.push(warning);
            }
            let mut fields = vec![d.id.split_once(':').map_or("", |(_, id)| id)];
            fields.extend(d.metadata["title"].as_str());
            fields.extend(
                d.metadata["tags"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str),
            );
            let mut counts = BTreeMap::<String, u32>::new();
            for field in fields {
                let tokens = words(field);
                if !tokens.is_empty() {
                    exact.entry(tokens.join(" ")).or_default().push(i)
                }
                for token in tokens {
                    *counts.entry(token).or_default() += 1;
                }
            }
            for field in [
                d.metadata["description"].as_str().unwrap_or(""),
                &d.body.visible,
            ] {
                for token in words(field) {
                    *counts.entry(token).or_default() += 1;
                }
            }
            lengths.push(counts.values().map(|&n| n as usize).sum());
            for (term, count) in counts {
                postings.entry(term).or_default().push((i, count));
            }
        }
        corpus.findings.sort_by(|a, b| {
            (&a.file, a.line, a.column, a.code).cmp(&(&b.file, b.line, b.column, b.code))
        });
        Ok(Self {
            snapshot: snapshot.id,
            config,
            markdown_files: snapshot.files.into_iter().map(|s| s.file).collect(),
            docs: corpus.docs,
            ids,
            bundles: corpus.bundles,
            postings,
            exact,
            lengths,
            reverse,
            findings: corpus.findings,
        })
    }

    /// Count blocking findings without treating policy warnings as malformed input.
    pub fn errors(&self) -> usize {
        self.findings
            .iter()
            .filter(|d| d.severity == "error")
            .count()
    }
}

/// Distinct normalized query terms in deterministic iteration order.
pub(crate) type Terms = BTreeSet<String>;

#[cfg(test)]
mod tests {
    #[test]
    fn tokenization() {
        assert_eq!(
            super::words("HTTPServer/myURL.api_name-v2+Ａ.B"),
            ["http", "server", "my", "url", "api", "name", "v2", "a", "b"]
        );
    }
}
