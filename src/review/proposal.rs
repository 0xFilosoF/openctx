//! Turn explicit implementation evidence into reviewable actions. Never edit a bundle.

use {
    super::*,
    serde::{Deserialize, Serialize},
};

#[derive(Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(deny_unknown_fields)]
struct Citation {
    kind: String,
    path: String,
    lines: [usize; 2],
    label: String,
}
fn note(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 2048 && !s.chars().any(char::is_control)
}
impl Citation {
    fn valid(&self) -> bool {
        matches!(
            self.kind.as_str(),
            "test" | "diff" | "adr" | "benchmark" | "decision"
        ) && relative(&self.path)
            && self.lines[0] > 0
            && self.lines[0] <= self.lines[1]
            && note(&self.label)
    }
}

#[derive(Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(deny_unknown_fields)]
struct Contrary {
    citation: Citation,
    disposition: String,
    reason: String,
}

#[derive(Serialize, Deserialize, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum Action {
    Create,
    Amend,
    Retire,
    NoChange,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Review {
    action: Action,
    reason: String,
    citations: BTreeSet<Citation>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Decision {
    id: String,
    action: Action,
    claim: String,
    owner: Option<String>,
    citations: BTreeSet<Citation>,
    #[serde(default)]
    contrary: BTreeSet<Contrary>,
    replacement: Option<String>,
    review: Option<Review>,
}

impl Decision {
    fn action(&self) -> Action {
        self.review.as_ref().map_or(self.action, |r| r.action)
    }

    fn validate(&self, index: &Index, affected: &BTreeSet<String>) -> Result<()> {
        let valid = |citations: &BTreeSet<Citation>| {
            !citations.is_empty() && citations.iter().all(Citation::valid)
        };
        let invalid = || {
            Error::usage(
                "Use a qualified rule ID, a short decision, cited evidence and a reason for each review or alternative.",
            )
        };
        if !qualified(&self.id)
            || !note(&self.claim)
            || !valid(&self.citations)
            || self.owner.as_deref().is_some_and(|s| !note(s))
            || self
                .review
                .as_ref()
                .is_some_and(|r| !note(&r.reason) || !valid(&r.citations))
            || self.contrary.iter().any(|c| {
                !c.citation.valid()
                    || !note(&c.reason)
                    || !matches!(c.disposition.as_str(), "rejected" | "unresolved")
            })
        {
            return Err(invalid());
        }
        let (alias, path) = self.id.split_once(':').ok_or_else(invalid)?;
        let bundle = index
            .config
            .bundles
            .iter()
            .find(|b| b.alias == alias)
            .ok_or_else(invalid)?;
        let exists = index.ids.contains_key(&self.id);
        match self.action() {
            Action::Create => {
                let file = bundle.file(&format!("{path}.md"));
                if exists
                    || index.markdown_files.contains(&file)
                    || matches!(path.rsplit('/').next(), Some("index" | "log"))
                {
                    return Err(Error::usage(
                        "The proposed ID is occupied or reserved. Review the existing rule.",
                    ));
                }
            }
            Action::NoChange if !exists && self.action == Action::Create => {}
            _ if !exists || !affected.contains(&self.id) => {
                return Err(Error::usage(
                    "Select an affected existing rule or add it with --rule.",
                ));
            }
            _ => {}
        }
        if self.action() == Action::Retire {
            let Some(replacement) = self.replacement.as_ref().and_then(|id| index.ids.get(id))
            else {
                return Err(Error::usage(
                    "Retirement needs an existing replacement for review.",
                ));
            };
            let doc = &index.docs[*replacement];
            if doc.id == self.id || doc.alias != alias || doc.status == "deprecated" {
                return Err(Error::usage(
                    "Use a different current replacement in the same bundle.",
                ));
            }
        } else if self.replacement.is_some() && self.action != Action::Retire {
            return Err(Error::usage("Only a retirement may specify a replacement."));
        }
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Evidence {
    schema: String,
    snapshot_id: String,
    // Required and explicitly null for a path-only handoff.
    code_ref: Value,
    paths: BTreeSet<String>,
    decisions: Vec<Decision>,
}

/// Refuse to attach a reviewer's decisions to another selection or revision.
fn decisions(
    text: &str,
    index: &Index,
    req: &Resolved,
    code: Option<&str>,
    affected: &BTreeSet<String>,
) -> Result<BTreeMap<String, Decision>> {
    let input: Evidence = serde_json::from_str(text)
        .map_err(|_| Error::usage("Invalid proposal-evidence.v1 JSON."))?;
    if input.schema != "proposal-evidence.v1" {
        return Err(Error::usage("Expected proposal-evidence.v1."));
    }
    if input.snapshot_id != index.snapshot
        || input.code_ref != json!(code)
        || input.paths != req.paths
    {
        return Err(Error::new(
            6,
            "STALE_PROPOSAL",
            "Refresh the evidence against the current snapshot, code revision and paths.",
        ));
    }
    let mut by_id = BTreeMap::new();
    for d in input.decisions {
        d.validate(index, affected)?;
        if by_id.insert(d.id.clone(), d).is_some() {
            return Err(Error::usage(
                "Supply one decision per rule and record contrary evidence there.",
            ));
        }
    }
    Ok(by_id)
}

pub(crate) fn propose(
    index: &Index,
    req: &Resolved,
    provided: Option<&str>,
    rules: Vec<String>,
    text: Option<&str>,
) -> Result<Value> {
    req.verify(&index.snapshot)?;
    let code = req
        .comparison
        .as_ref()
        .map(|r| r.head.as_str())
        .or(provided);
    if code.is_some_and(|s| !full_commit(s)) {
        return Err(Error::usage("Supply a full lowercase code commit ID."));
    }
    let scope = Scope::collect(index, req);
    let mut affected = protected(index, req);
    for id in rules {
        if !index.ids.contains_key(&id) {
            return Err(Error::usage("Use an existing qualified ID with --rule."));
        }
        affected.insert(id);
    }
    affected.extend(
        scope
            .direct
            .keys()
            .chain(scope.indirect.keys())
            .map(|i| index.docs[*i].id.clone()),
    );
    let decisions = text
        .map(|s| decisions(s, index, req, code, &affected))
        .transpose()?
        .unwrap_or_default();
    affected.extend(decisions.keys().cloned());
    let mut proposals = Vec::new();
    for id in &affected {
        let position = index.ids.get(id);
        let doc = position.map(|&i| &index.docs[i]);
        let decision = decisions.get(id);
        let action = decision.map_or(Action::NoChange, Decision::action);
        let mut questions = Vec::new();
        let state = match decision {
            None => {
                questions.push("What evidence supports a change or confirms the current behavior?");
                "needs_evidence"
            }
            Some(d) if d.contrary.iter().any(|c| c.disposition == "unresolved") => {
                questions.push(
                    "Which source governs this decision? Resolve the conflict with the owner.",
                );
                "conflict"
            }
            Some(_) => "for_review",
        };
        let owner = decision
            .and_then(|d| d.owner.as_deref())
            .or_else(|| doc.and_then(|d| d.metadata["x-openctx-owner"].as_str()));
        if owner.is_none() {
            questions.push("Who owns this decision?");
        }
        proposals.push(json!({"id":id,"action":action,"state":state,"owner":owner,
            "source":doc.map(source),"evidence":decision,"open_questions":questions,
            "direct":position.is_some_and(|i|scope.direct.contains_key(i)),
            "references":position.and_then(|i|scope.indirect.get(i)).cloned().unwrap_or_default()}));
    }
    let mut questions = Vec::new();
    if proposals.is_empty() {
        questions
            .push("Which behavior should the team protect? Supply a test or explicit decision.");
    }
    if code.is_none() {
        questions.push("Which code commit should the reviewer verify?");
    }
    Ok(
        json!({"schema":"proposal.v1","snapshot_id":index.snapshot,"as_of":utc(req.as_of),
        "code_ref":code,"code_base":req.comparison.as_ref().map(|c|&c.base),
        "paths":req.paths,"affected":affected,"proposals":proposals,"open_questions":questions,
        "unresolved":scope.unresolved,"warnings":index.warnings()}),
    )
}
