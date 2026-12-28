//! Shared impact scope and read-only handoffs for knowledge maintainers.

pub(crate) mod drift;
pub(crate) mod proposal;
use {
    crate::{domain::*, index::Index, okf::Concept},
    std::collections::{BTreeMap, BTreeSet},
};

/// A match is a reason to inspect the rule. It cannot establish a changed claim.
struct Direct {
    patterns: Vec<String>,
    file_changed: bool,
}

/// The direct matches, a single reverse hop, and paths that could not be resolved.
pub(crate) struct Scope<'a> {
    direct: BTreeMap<usize, Direct>,
    indirect: BTreeMap<usize, Vec<&'a str>>,
    unresolved: BTreeSet<&'a str>,
}

impl<'a> Scope<'a> {
    pub fn collect(index: &'a Index, req: &'a Resolved) -> Self {
        let mut unresolved = BTreeSet::new();
        for path in &req.paths {
            if path.ends_with(".md")
                && index
                    .config
                    .bundles
                    .iter()
                    .any(|b| b.root == "." || path.starts_with(&format!("{}/", b.root)))
            {
                unresolved.insert(path.as_str());
            }
        }
        let mut direct = BTreeMap::new();
        let mut indirect = BTreeMap::<usize, Vec<&str>>::new();
        for (i, d) in index.docs.iter().enumerate() {
            let file_changed = unresolved.remove(d.file.as_str());
            let patterns = d.matched(&req.paths);
            if file_changed || !patterns.is_empty() {
                direct.insert(
                    i,
                    Direct {
                        patterns,
                        file_changed,
                    },
                );
                for &j in &index.reverse[i] {
                    indirect.entry(j).or_default().push(&d.id);
                }
            }
        }
        indirect.retain(|i, _| !direct.contains_key(i));
        unresolved.retain(|path| {
            !index.markdown_files.contains(*path) || index.errors().any(|d| d.file == **path)
        });
        Self {
            direct,
            indirect,
            unresolved,
        }
    }

    /// Retain the original impact wire shape independently of the richer review reports.
    pub fn impact(&self, index: &Index, req: &Resolved) -> Value {
        let describe = |i: usize| {
            let d = &index.docs[i];
            json!({"id":d.id,"file":d.file,"owner":d.metadata["x-openctx-owner"].as_str(),"status":d.status})
        };
        let direct: Vec<_> = self
            .direct
            .iter()
            .map(|(&i, hit)| {
                let mut item = describe(i);
                item["patterns"] = json!(hit.patterns);
                item["file_changed"] = json!(hit.file_changed);
                item
            })
            .collect();
        let inbound: Vec<_> = self
            .indirect
            .iter()
            .map(|(&i, ids)| {
                let mut item = describe(i);
                item["references"] = json!(ids);
                item
            })
            .collect();
        json!({"schema":"impact.v1","snapshot_id":index.snapshot,"paths":req.paths,
            "code_base":req.comparison.as_ref().map(|r|&r.base),"code_ref":req.comparison.as_ref().map(|r|&r.head),
            "scope":if req.comparison.is_some(){"Committed changes and explicit paths. Unstaged and untracked changes are excluded. Knowledge is local."}else{"Explicit paths and local knowledge."},
            "direct":direct,"indirect":inbound,"unresolved":self.unresolved,"warnings":index.warnings()})
    }
}

/// Return every reachable protected ID, including broken and retired references.
/// Delivery uses stricter traversal. Review must also locate the source of a failure.
fn protected(index: &Index, req: &Resolved) -> BTreeSet<String> {
    obligations(index, req.required.iter())
}

fn obligations<'a>(index: &'a Index, roots: impl Iterator<Item = &'a String>) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    let mut queue: Vec<_> = roots.collect();
    while let Some(id) = queue.pop() {
        if !ids.insert(id.clone()) {
            continue;
        }
        if let Some(&i) = index.ids.get(id) {
            let doc = &index.docs[i];
            if doc.status == "deprecated" {
                queue.extend(&doc.replacement);
            } else {
                queue.extend(&doc.requires);
            }
        }
    }
    ids
}

fn full_commit(commit: &str) -> bool {
    matches!(commit.len(), 40 | 64)
        && commit
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

/// Only expose the evidence reference and the OKF reader's sanitized sources.
fn source(d: &Concept) -> Value {
    let start = d.body.line;
    let lines =
        (!d.body.text.is_empty()).then(|| [start, start + d.body.text.matches('\n').count()]);
    json!({"file":d.file,"sha256":d.hash,"lines":lines,"sources":d.sources})
}
