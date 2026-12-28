//! Compare reviewed, repository-specific code anchors with fixed local Git heads.
//! Findings indicate review work. A separate reviewer judges the actual meaning.

use {
    super::*,
    crate::{adapters::git::History, retrieval},
    serde::{Deserialize, Serialize},
    std::{
        path::Path,
        time::{Duration, Instant},
    },
};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Anchor {
    repository: String,
    commit: String,
}

pub(crate) struct Repositories {
    primary: String,
    histories: BTreeMap<String, History>,
}

impl Repositories {
    /// Only the operator can authorize checkout paths. Missing secondary checkouts
    /// leave their rules unknown. A failed primary comparison is a command error.
    pub fn open(
        root: &Path,
        head: &str,
        cwd: &Path,
        primary: String,
        other: Vec<String>,
    ) -> Result<Self> {
        if !identifier(&primary) || other.len() > 16 {
            return Err(Error::usage(
                "Use a short repository alias and at most 16 additional checkouts.",
            ));
        }
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut names = BTreeSet::from([primary.clone()]);
        let mut histories =
            BTreeMap::from([(primary.clone(), History::open(root, head, deadline)?)]);
        for arg in other {
            let Some((name, path)) = arg.split_once('=') else {
                return Err(Error::usage(
                    "Specify --repo NAME=DIR for each authorized checkout.",
                ));
            };
            if !identifier(name) || !names.insert(name.to_owned()) || path.is_empty() {
                return Err(Error::usage(
                    "Use a distinct repository alias and checkout directory.",
                ));
            }
            let path = cwd.join(path);
            if path.join(".git").exists() {
                match History::open(&path, "HEAD", deadline) {
                    Ok(history) => {
                        histories.insert(name.to_owned(), history);
                    }
                    Err(e) if e.code == "GIT_UNAVAILABLE" => {}
                    Err(e) => return Err(e),
                }
            }
        }
        Ok(Self { primary, histories })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize)]
#[serde(rename_all = "snake_case")]
enum State {
    #[default]
    Clean,
    ReviewNeeded,
    Unknown,
    Invalid,
}

#[derive(Default)]
struct Finding {
    state: State,
    reasons: BTreeSet<&'static str>,
    anchor: Option<Anchor>,
    changed: BTreeSet<String>,
    since: BTreeSet<String>,
    deleted: BTreeSet<String>,
    lost: BTreeSet<String>,
    references: BTreeSet<String>,
    reviewed_head: bool,
}

impl Finding {
    fn flag(&mut self, state: State, reason: &'static str) {
        self.state = self.state.max(state);
        self.reasons.insert(reason);
    }

    fn audit(&mut self, index: &Index, req: &Resolved, i: usize, protected: bool) {
        let doc = &index.docs[i];
        match doc.metadata.get("x-openctx-reviewed-code") {
            None => self.flag(State::Unknown, "missing_anchor"),
            Some(value) => match serde_json::from_value::<Anchor>(value.clone()) {
                Ok(a) if identifier(&a.repository) && full_commit(&a.commit) => {
                    self.anchor = Some(a)
                }
                _ => self.flag(State::Invalid, "invalid_anchor"),
            },
        }
        if doc.sources.is_empty() {
            self.flag(State::Unknown, "missing_evidence");
        }
        match doc.freshness(req.as_of) {
            "stale" => self.flag(State::ReviewNeeded, "expired_evidence"),
            "malformed" => self.flag(State::Invalid, "invalid_deadline"),
            _ => {}
        }
        for warning in &doc.warnings {
            match warning.code {
                "BROKEN_LINK" => self.flag(State::Invalid, "broken_link"),
                "BAD_PATTERN" | "BAD_EXTENSION" | "BAD_SOURCE" | "BAD_SOURCE_TIME"
                | "BAD_VERIFICATION" => self.flag(State::Invalid, "invalid_metadata"),
                _ => {}
            }
        }
        if doc.status == "deprecated" {
            if retrieval::redirect(index, i).is_err() {
                self.flag(State::Invalid, "broken_replacement");
            }
        } else {
            if doc.status != "stable" {
                self.flag(State::ReviewNeeded, "not_stable");
            }
            if protected && doc.trust(req.as_of) < req.policy.min_trust {
                self.flag(State::ReviewNeeded, "insufficient_trust");
            }
            if protected && doc.empty_rule() {
                self.flag(State::Invalid, "empty_rule");
            }
            if doc.invalid_requires
                || (!doc.requires.is_empty() && retrieval::closure(index, i, req).is_err())
            {
                self.flag(State::Invalid, "blocked_dependency");
            }
        }
    }

    /// Keep the PR diff and review-to-head diff separate. Include both sides of
    /// a rename and check the whole head tree before declaring a glob empty.
    fn compare(
        &mut self,
        doc: &Concept,
        req: &Resolved,
        policies: &[&PathPolicy],
        repos: &mut Repositories,
    ) -> Result<()> {
        let primary = self
            .anchor
            .as_ref()
            .is_none_or(|a| a.repository == repos.primary);
        let matches = |path: &str| {
            doc.patterns.iter().any(|(_, g)| g.is_match(path))
                || (primary && policies.iter().any(|p| p.matches(path)))
        };
        self.changed = req
            .paths
            .iter()
            .filter(|p| **p == doc.file || primary && matches(p))
            .cloned()
            .collect();
        let name = self
            .anchor
            .as_ref()
            .map_or(&repos.primary, |a| &a.repository);
        let Some(history) = repos.histories.get_mut(name) else {
            self.flag(State::Unknown, "unavailable_repository");
            return Ok(());
        };
        if let Some(anchor) = &self.anchor {
            if history.head.len() != anchor.commit.len() {
                self.flag(State::Invalid, "invalid_anchor");
                return Ok(());
            }
            self.reviewed_head = history.head == anchor.commit;
            if let Some(changes) = history.since(&anchor.commit)? {
                self.since = changes.iter().filter(|p| matches(p)).cloned().collect();
                if !self.since.is_empty() {
                    self.flag(State::ReviewNeeded, "code_changed");
                }
            } else {
                self.flag(State::Unknown, "unavailable_or_diverged_history");
            }
        }
        self.deleted = self.since.difference(&history.files).cloned().collect();
        if primary && self.state >= State::Unknown {
            self.deleted.extend(
                self.changed
                    .difference(&history.files)
                    .filter(|p| **p != doc.file)
                    .cloned(),
            );
        }
        if !self.deleted.is_empty() {
            self.flag(State::ReviewNeeded, "deleted_target");
            let mapped = policies
                .iter()
                .filter(|_| primary)
                .flat_map(|p| p.patterns());
            for (pattern, glob) in doc.patterns.iter().map(|(p, g)| (p, g)).chain(mapped) {
                if self.deleted.iter().any(|p| glob.is_match(p))
                    && !history.files.iter().any(|p| glob.is_match(p))
                {
                    self.lost.insert(pattern.clone());
                }
            }
            if !self.lost.is_empty() {
                self.flag(State::ReviewNeeded, "lost_all_targets");
            }
        }
        Ok(())
    }

    fn report(&self, id: &str, doc: Option<&Concept>, protected: bool) -> Value {
        let next = match self.state {
            State::Clean => "Keep the existing review.",
            State::ReviewNeeded => {
                "Review the affected behavior and refresh evidence after approval."
            }
            State::Unknown => {
                "Supply the missing source, authorized checkout or complete review history."
            }
            State::Invalid => "Repair the rule, links or review metadata before delivery.",
        };
        let mut reasons = self.reasons.clone();
        if reasons.is_empty() {
            reasons.insert("no_changes_since_review");
        }
        json!({"id":id,"state":self.state,"reasons":reasons,"next_action":next,"protected":protected,
            "owner":doc.and_then(|d| d.metadata["x-openctx-owner"].as_str()),"evidence":doc.map(source),
            "reviewed_code":self.anchor,"direct":!self.changed.is_empty(),"changed_paths":self.changed,"since_review":self.since,
            "deleted":self.deleted,"lost_patterns":self.lost,"references":self.references})
    }
}

pub(crate) fn report(
    index: &Index,
    req: &Resolved,
    mut repos: Repositories,
    gate: bool,
) -> Result<Value> {
    req.verify(&index.snapshot)?;
    let scope = Scope::collect(index, req);
    let mut protections = BTreeMap::<String, Vec<&PathPolicy>>::new();
    for policy in index
        .config
        .policies
        .iter()
        .filter(|p| req.delivery.matches.contains_key(&p.id))
    {
        for id in obligations(index, policy.require.iter()) {
            protections.entry(id).or_default().push(policy);
        }
    }
    let mut findings = BTreeMap::<&str, Finding>::new();
    let mut dependents = Vec::new();
    for (i, d) in index.docs.iter().enumerate() {
        let policies = protections.get(&d.id).map_or(&[][..], Vec::as_slice);
        let mut item = Finding::default();
        item.audit(index, req, i, !policies.is_empty());
        item.compare(d, req, policies, &mut repos)?;
        if !item.since.is_empty() || !item.changed.is_empty() {
            let pending = !item.since.is_empty() || item.state != State::Clean;
            for &j in &index.reverse[i] {
                dependents.push((j, &d.id, pending));
            }
        }
        findings.insert(&d.id, item);
    }
    for (i, id, pending) in dependents {
        let item = findings
            .get_mut(index.docs[i].id.as_str())
            .expect("indexed dependent");
        item.references.insert(id.clone());
        if pending && !item.reviewed_head {
            item.flag(State::ReviewNeeded, "affected_reference");
        }
    }
    for id in protections.keys() {
        if !index.ids.contains_key(id) {
            let item = findings.entry(id).or_default();
            item.flag(State::Invalid, "missing_rule");
            item.changed.extend(
                req.paths
                    .iter()
                    .filter(|path| protections[id].iter().any(|p| p.matches(path)))
                    .cloned(),
            );
        }
    }
    let mut blocking = Vec::new();
    let mut items = Vec::new();
    for (id, item) in findings {
        let protected = protections.contains_key(id);
        if protected && item.state != State::Clean {
            blocking.push(id);
        }
        items.push(item.report(id, index.ids.get(id).map(|i| &index.docs[*i]), protected));
    }
    let heads: BTreeMap<_, _> = repos
        .histories
        .iter()
        .map(|(name, history)| (name, &history.head))
        .collect();
    let result = json!({"schema":"drift.v1","snapshot_id":index.snapshot,"as_of":utc(req.as_of),
        "code_base":req.comparison.as_ref().map(|c|&c.base),"code_ref":heads[&repos.primary],"repository":repos.primary,
        "heads":heads,"paths":req.paths,"matched_policies":req.delivery.matches,"unresolved":scope.unresolved,
        "findings":items,"warnings":index.warnings(),"gate":{"enforced":gate,"passed":blocking.is_empty(),"blocking":blocking}});
    if gate && !blocking.is_empty() {
        return Err(
            Error::new(5, "DRIFT_FAILED", "Review unresolved protected rules.").details(result),
        );
    }
    Ok(result)
}
