//! Select eligible concepts and resolve mandatory references.
//!
//! [`rank()`] orders candidates. The packet builder calls [`closure`] separately
//! because an optional hit and all of its obligations must fit together.

mod rank;
pub(crate) use rank::{Hit, Purpose, Ranked, Strategy, micros, rank};
use {
    crate::{domain::*, index::Index, okf::Concept},
    std::collections::{BTreeMap, BTreeSet},
};

/// Return the first policy reason that excludes a concept, or `None` if it is eligible.
pub(crate) fn exclusion(doc: &Concept, req: &Resolved) -> Option<&'static str> {
    if !req.includes(&doc.alias) {
        return Some("out_of_scope");
    }
    match doc.status.as_str() {
        "draft" if !req.policy.allow_drafts => return Some("draft"),
        "deprecated" => return Some("deprecated"),
        "stable" | "draft" => {}
        _ => return Some("unknown_status"),
    }
    if doc.trust(req.as_of) < req.policy.min_trust {
        return Some("trust");
    }
    if !req.policy.allow_stale && matches!(doc.freshness(req.as_of), "stale" | "malformed") {
        return Some("stale");
    }
    None
}

/// A policy decision whose failure can become an omission reason for optional evidence.
type PolicyResult<T> = std::result::Result<T, &'static str>;

/// Follow at most eight replacement links and retain the retired IDs for citations.
/// The caller still needs to check the destination against the request policy.
pub(crate) fn redirect(index: &Index, mut i: usize) -> PolicyResult<(usize, Vec<String>)> {
    let mut old = Vec::new();
    while index.docs[i].status == "deprecated" {
        let d = &index.docs[i];
        if old.contains(&d.id) {
            return Err("redirect_cycle");
        }
        if old.len() >= 8 {
            return Err("redirect_limit");
        }
        old.push(d.id.clone());
        i = *d
            .replacement
            .as_ref()
            .and_then(|id| index.ids.get(id))
            .ok_or("missing_replacement")?;
    }
    Ok((i, old))
}

/// Required document positions and their redirect chains, excluding the starting concept.
pub(crate) type Dependencies = BTreeMap<usize, Vec<String>>;

/// Traverse only validated same-bundle obligations. Dense IDs are in lexical
/// order, so shared dependencies have a single stable position.
pub(crate) fn closure(index: &Index, root: usize, req: &Resolved) -> PolicyResult<Dependencies> {
    /// Track the current recursion path separately from dependencies already collected.
    struct Visit<'a> {
        index: &'a Index,
        req: &'a Resolved,
        active: BTreeSet<usize>,
        all: Dependencies,
    }
    impl Visit<'_> {
        /// Reject a cycle on the active path and reuse shared dependencies across branches.
        fn add(&mut self, i: usize, old: Vec<String>) -> PolicyResult<()> {
            if self.active.contains(&i) {
                return Err("requirement_cycle");
            }
            if self.all.contains_key(&i) {
                return Ok(());
            }
            if self.all.len() >= 32 {
                return Err("requirement_limit");
            }
            let d = &self.index.docs[i];
            if d.empty_rule() && !self.active.is_empty() {
                return Err("empty_rule");
            }
            if d.invalid_requires {
                return Err("invalid_requirement");
            }
            self.active.insert(i);
            self.all.insert(i, old);
            for id in &d.requires {
                let target = *self.index.ids.get(id).ok_or("missing_requirement")?;
                let (next, old) = redirect(self.index, target)?;
                if exclusion(&self.index.docs[next], self.req).is_some() {
                    return Err("filtered_requirement");
                }
                self.add(next, old)?;
            }
            self.active.remove(&i);
            Ok(())
        }
    }
    let mut visit = Visit {
        index,
        req,
        active: BTreeSet::new(),
        all: BTreeMap::new(),
    };
    visit.add(root, Vec::new())?;
    visit.all.remove(&root);
    Ok(visit.all)
}

/// Resolved roots in qualified-ID order. Required dependencies are checked before discovery.
pub(crate) type Groups = BTreeMap<usize, RequiredGroup>;

#[derive(Default)]
pub(crate) struct RequiredGroup {
    pub redirects: Vec<String>,
    pub dependencies: Dependencies,
}

/// Resolve the same root for the offline policy check and runtime delivery.
fn required_root(index: &Index, id: &str, req: &Resolved) -> Result<(usize, Vec<String>)> {
    let &i = index
        .ids
        .get(id)
        .ok_or_else(|| Error::required(format!("Required ID {id} is missing.")))?;
    let (target, chain) = redirect(index, i)
        .map_err(|why| Error::required(format!("Cannot resolve {id} ({why}).")))?;
    let doc = &index.docs[target];
    if let Some(reason) = exclusion(doc, req) {
        return Err(Error::required(format!(
            "Required concept is excluded ({reason})."
        )));
    }
    if doc.empty_rule() {
        return Err(Error::required(format!(
            "Required rule {id} has an empty body."
        )));
    }
    Ok((target, chain))
}

/// Check each configured policy independently, without guessing a sample path.
pub(crate) fn policy_issues(index: &Index, now: time::OffsetDateTime) -> Result<Vec<Diagnostic>> {
    let mut out = Vec::new();
    let mut request = Request::new();
    request.task = Some("check".into());
    let mut req = request.resolve(&index.config, now, None)?;
    for policy in &index.config.policies {
        req.policy.min_trust = policy.min_trust.max(index.config.selection.min_trust);
        for id in &policy.require {
            let result = required_root(index, id, &req)
                .and_then(|(i, _)| closure(index, i, &req).map_err(Error::required));
            if let Err(error) = result {
                out.push(Diagnostic::new(
                    index.config.origin.as_deref().unwrap_or("openctx.toml"),
                    1,
                    "POLICY_UNAVAILABLE",
                    "policy",
                    format!(
                        "Policy {} cannot deliver {id}. {}",
                        policy.id, error.message
                    ),
                ));
            }
        }
    }
    Ok(out)
}

fn required_groups(index: &Index, req: &Resolved) -> Result<Groups> {
    let mut groups = Groups::new();
    for id in &req.required {
        let (target, chain) = required_root(index, id, req)?;
        let group = groups.entry(target).or_default();
        for old in chain {
            if !group.redirects.contains(&old) {
                group.redirects.push(old);
            }
        }
    }
    for (&i, group) in &mut groups {
        group.dependencies = closure(index, i, req).map_err(|why| {
            Error::required(format!("Cannot deliver {} ({why}).", index.docs[i].id))
        })?;
    }
    Ok(groups)
}

/// Fix the eligible set before computing any ranking statistic or taking a top-k.
fn exclusions(index: &Index, req: &Resolved, audit: bool) -> Vec<Option<&'static str>> {
    index
        .docs
        .iter()
        .map(|doc| {
            if audit && req.includes(&doc.alias) {
                None
            } else {
                exclusion(doc, req)
            }
        })
        .collect()
}
