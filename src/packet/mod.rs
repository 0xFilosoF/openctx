//! Fit ranked concepts and their dependencies into a serialized evidence packet.
//!
//! [`admit`] tries complete groups before excerpting optional bodies. [`Fitter::fit`]
//! measures the final representation so citations and omission reports count too.

pub(crate) mod render;
use {
    crate::{
        domain::*,
        index::{Index, Terms, fold, words},
        retrieval::{Hit, Ranked, closure, micros},
    },
    std::{
        collections::{BTreeMap, BTreeSet},
        ops::Range,
    },
};

/// A complete serialized packet and the measurements used by the CLI and evaluation.
pub(crate) struct Rendered {
    pub bytes: String,
    /// Length in the request's budget unit, which may differ from the UTF-8 byte count.
    pub size: usize,
    pub outcome: &'static str,
    pub ids: Vec<String>,
    /// A cited excerpt counts as an ID but cannot establish full delivery.
    pub full_ids: Vec<String>,
}

/// Count UTF-8 bytes or ordinary `cl100k_base` tokens in the serialized output.
pub(crate) fn measure(budget: Budget, output: &str) -> usize {
    #[cfg(feature = "tokenizer")]
    if budget.tokenizer.is_some() {
        return tiktoken_rs::cl100k_base_singleton()
            .encode_ordinary(output)
            .len();
    }
    let _ = budget;
    output.len()
}

/// An admitted document with an optional byte range into its original Markdown body.
#[derive(Clone)]
struct Pick {
    doc: usize,
    required: bool,
    redirects: Vec<String>,
    excerpt: Option<Range<usize>>,
}

/// A tentative packet. Cloning the state lets an entire evidence group succeed or fail together.
#[derive(Default, Clone)]
struct State {
    picks: Vec<Pick>,
    omitted: BTreeMap<&'static str, usize>,
    samples: Vec<(usize, &'static str)>,
}
impl State {
    /// Count all omissions but retain only a bounded sample for explanations.
    fn omit(&mut self, doc: usize, why: &'static str) {
        *self.omitted.entry(why).or_default() += 1;
        if self.samples.len() < 8 {
            self.samples.push((doc, why))
        }
    }

    /// Merge duplicate picks. Upgrading an excerpt to mandatory evidence restores its full body.
    fn add(&mut self, doc: usize, required: bool, redirects: Vec<String>) {
        if let Some(pick) = self.picks.iter_mut().find(|p| p.doc == doc) {
            if required {
                pick.required = true;
                pick.excerpt = None;
            }
            if pick.redirects.is_empty() {
                pick.redirects = redirects
            }
        } else {
            self.picks.push(Pick {
                doc,
                required,
                redirects,
                excerpt: None,
            })
        }
    }
}

/// Shared context for rendering different candidate selections against the same budget.
struct Fitter<'a> {
    index: &'a Index,
    req: &'a Resolved,
    hits: BTreeMap<usize, &'a Hit>,
    /// Snapshot warnings. Any of them makes the packet partial.
    scan: Vec<Value>,
    requirements: Option<Value>,
    route: Option<&'a crate::semantic::Route>,
}
impl Fitter<'_> {
    /// Convert a body byte range to a citation with inclusive source line numbers.
    fn item(&self, pick: &Pick) -> Value {
        let d = &self.index.docs[pick.doc];
        let empty = Hit::default();
        let h = self.hits.get(&pick.doc).copied().unwrap_or(&empty);
        let body = &d.body;
        let range = pick.excerpt.clone().unwrap_or(0..body.text.len());
        let text = &body.text[range.clone()];
        let breaks = |s: &str| s.as_bytes().iter().filter(|&&b| b == b'\n').count();
        let start = body.line + breaks(&body.text[..range.start]);
        let lines = (!text.is_empty()).then(|| [start, start + breaks(text)]);
        let mut item = json!({"id":d.id,"type":d.kind,"title":d.title,"file":d.file,"sha256":d.hash,"lines":lines,
            "status":d.status,"trust":d.trust(self.req.as_of),"freshness":d.freshness(self.req.as_of),"attestation":d.attestation,"sources":d.sources,
            "required":pick.required,"excerpt":pick.excerpt.is_some(),"text":text,"score_micros":h.score(),"reasons":h.reasons(pick.required)});
        if let Some(support) = &h.support {
            item["semantic"] = json!(support);
        }
        if self.req.explain {
            item["explain"] = h.explain()
        }
        if d.deadline.is_some() {
            item["stale_after"] = d.metadata["stale_after"].clone()
        }
        if !pick.redirects.is_empty() {
            item["redirects"] = json!(pick.redirects)
        }
        item
    }

    /// Serialize a trial selection, dropping optional omission samples before rejecting it.
    /// Token budgets still enforce the absolute byte ceiling.
    fn fit(&self, state: &State) -> Option<Rendered> {
        let req = self.req;
        let ceiling = if req.budget.tokenizer.is_some() {
            MAX_BYTES
        } else {
            req.budget.limit
        };
        let min_bytes: usize = state
            .picks
            .iter()
            .map(|p| {
                p.excerpt
                    .as_ref()
                    .map_or_else(|| self.index.docs[p.doc].body.text.len(), Range::len)
            })
            .sum();
        if min_bytes > ceiling {
            return None;
        }
        let mut warnings = self.scan.clone();
        let mut items = Vec::new();
        let mut ids = Vec::new();
        for pick in &state.picks {
            let d = &self.index.docs[pick.doc];
            items.push(self.item(pick));
            ids.push(d.id.clone());
            warnings.extend(d.warnings.iter().map(|w| w.warning(&d.id)));
        }
        let cut = state.picks.iter().any(|p| p.excerpt.is_some());
        let outcome = if !self.scan.is_empty() {
            "partial"
        } else if items.is_empty() {
            "empty"
        } else if state.omitted.is_empty() && !cut {
            "ok"
        } else {
            "partial"
        };
        let mut packet = json!({"schema":"packet.v1","outcome":outcome,"snapshot_id":self.index.snapshot,
            "code_ref":req.comparison.as_ref().map(|r|&r.head),"as_of":utc(req.as_of),"ranking":RANKING,
            "role":req.role,"policy":req.policy,"budget":req.budget,"items":items,"omitted":state.omitted,"warnings":warnings});
        if let Some(route) = self.route {
            packet["schema"] = json!("packet.v2");
            packet["retrieval"] = json!(route);
            if route.route == Retrieval::Semantic {
                packet["ranking"] = json!("cosine-v1");
            }
        }
        if let Some(requirements) = &self.requirements {
            packet["requirements"] = requirements.clone();
        }
        if let Some(c) = &req.comparison {
            packet["code_base"] = json!(c.base);
            packet["code_scope"] = json!(
                "Committed changes only. Unstaged and untracked changes are excluded. Knowledge is local."
            );
        }
        let mut samples = if req.explain { state.samples.len() } else { 0 };
        loop {
            if samples > 0 {
                packet["omitted_samples"] = Value::Array(
                    state
                        .samples
                        .iter()
                        .take(samples)
                        .map(|(i, reason)| json!({"id":self.index.docs[*i].id,"reason":reason}))
                        .collect(),
                )
            } else {
                packet.as_object_mut()?.remove("omitted_samples");
            }
            let bytes = match req.format {
                Format::Json => json_line(&packet),
                Format::Md => render::markdown(&packet),
            };
            if bytes.len() <= ceiling {
                let size = measure(req.budget, &bytes);
                if size <= req.budget.limit {
                    return Some(Rendered {
                        bytes,
                        size,
                        outcome,
                        ids,
                        full_ids: state
                            .picks
                            .iter()
                            .filter(|p| p.excerpt.is_none() && !self.index.docs[p.doc].empty_rule())
                            .map(|p| self.index.docs[p.doc].id.clone())
                            .collect(),
                    });
                }
            }
            samples = samples.checked_sub(1)?;
        }
    }

    /// Try whole sections before blocks, ordering each group by the total weight of
    /// its distinct query terms and then by source offset.
    fn excerpts(&self, h: &Hit, terms: &Terms) -> Vec<Range<usize>> {
        if let Some(support) = &h.support {
            let [start, end] = support.body_bytes;
            return std::iter::once(start..end).collect();
        }
        let body = &self.index.docs[h.doc].body;
        let indirect = !h.patterns.is_empty() || !h.parents.is_empty();
        let mut choices = Vec::new();
        for units in [&body.sections, &body.blocks] {
            let mut ranked = Vec::new();
            for unit in units {
                if unit.raw.is_empty() || unit.raw.len() == body.text.len() {
                    continue;
                }
                let score = if terms.is_empty() {
                    0
                } else {
                    let found: BTreeSet<_> = words(&body.visible[unit.visible.clone()])
                        .into_iter()
                        .map(fold)
                        .collect();
                    micros(
                        found
                            .iter()
                            .filter_map(|key| terms.get(key))
                            .map(|t| t.idf)
                            .sum(),
                    )
                };
                if score > 0 || indirect {
                    ranked.push((std::cmp::Reverse(score), unit.raw.start, unit.raw.end))
                }
            }
            ranked.sort_unstable();
            choices.extend(ranked.into_iter().map(|(_, a, b)| a..b));
        }
        choices
    }
}

/// Report that no complete evidence group fits the item or output limit.
fn too_small() -> Error {
    Error::new(
        4,
        "BUDGET_TOO_SMALL",
        "Increase the budget or item limit to fit a complete evidence group.",
    )
}

/// Record the effective IDs once, including redirects and prerequisites of policy roots.
fn explain_requirements(index: &Index, req: &Resolved, ranked: &Ranked) -> Option<Value> {
    if !req.explain || req.delivery.matches.is_empty() {
        return None;
    }
    let mut delivery = req.delivery.clone();
    for h in ranked.hits.iter().filter(|h| h.required) {
        let root = &index.docs[h.doc].id;
        for old in &h.redirects {
            delivery
                .origins
                .entry(root.clone())
                .or_default()
                .insert(format!("redirect:{old}"));
        }
        for i in ranked.groups[&h.doc].dependencies.keys() {
            delivery
                .origins
                .entry(index.docs[*i].id.clone())
                .or_default()
                .insert(format!("requires:{root}"));
        }
    }
    let mut report = json!(delivery);
    report["min_trust"] = json!(req.policy.min_trust);
    Some(report)
}

fn fitter<'a>(index: &'a Index, req: &'a Resolved, ranked: &'a Ranked) -> Fitter<'a> {
    Fitter {
        index,
        req,
        hits: ranked
            .hits
            .iter()
            .filter(|h| h.seed() || !h.parents.is_empty())
            .map(|h| (h.doc, h))
            .collect(),
        scan: index.warnings(),
        requirements: explain_requirements(index, req, ranked),
        route: ranked.route.as_ref(),
    }
}

/// Check the mandatory serialization with the route information known so far.
/// The final fit includes any provider fingerprint or degradation reason.
pub(crate) fn preflight(index: &Index, req: &Resolved, ranked: &Ranked) -> Result<()> {
    mandatory(&fitter(index, req, ranked), ranked).map(|_| ())
}

/// Build a packet from ranked hits. Required concepts and their obligations must fit in full.
pub(crate) fn pack(index: &Index, req: &Resolved, ranked: &Ranked) -> Result<Rendered> {
    let fitter = fitter(index, req, ranked);
    let required = mandatory(&fitter, ranked)?;
    admit(&fitter, ranked, &required, None)
}

/// Preserve the established root order and the full text of every prerequisite.
fn mandatory(fitter: &Fitter<'_>, ranked: &Ranked) -> Result<State> {
    let mut state = State {
        omitted: ranked.gaps.clone(),
        ..State::default()
    };
    for (&doc, group) in &ranked.groups {
        if state.picks.iter().any(|pick| pick.doc == doc) {
            continue;
        }
        state.add(doc, true, fitter.hits[&doc].redirects.clone());
        for (&dependency, redirects) in &group.dependencies {
            state.add(dependency, true, redirects.clone());
        }
        if state.picks.len() > fitter.req.max_items || fitter.fit(&state).is_none() {
            return Err(too_small());
        }
    }
    Ok(state)
}

/// Admit optional hits in rank order, starting with the already fitted mandatory groups.
///
/// If the omission summary overflows the first pass, reserve its size on
/// the second pass. This lets smaller excerpts use the remaining budget.
fn admit(
    fitter: &Fitter<'_>,
    ranked: &Ranked,
    required: &State,
    reserve: Option<&BTreeMap<&'static str, usize>>,
) -> Result<Rendered> {
    let index = fitter.index;
    let req = fitter.req;
    let can_admit = |trial: &State| {
        if let Some(reserve) = reserve {
            let mut projected = trial.clone();
            for (&why, &count) in reserve {
                let n = projected.omitted.entry(why).or_default();
                *n = (*n).max(count);
            }
            fitter.fit(&projected).is_some()
        } else {
            fitter.fit(trial).is_some()
        }
    };
    let mut state = required.clone();
    let mut accepted = Vec::new();
    let mut any_valid = !state.picks.is_empty();
    for h in ranked.hits.iter().filter(|h| !h.required) {
        if state.picks.iter().any(|p| p.doc == h.doc) {
            continue;
        }
        let deps = match closure(index, h.doc, req) {
            Ok(group) => group,
            Err(reason) => {
                state.omit(h.doc, reason);
                continue;
            }
        };
        any_valid = true;
        let mut trial = state.clone();
        let slot = trial.picks.len();
        trial.add(h.doc, false, h.redirects.clone());
        for (i, redirects) in deps {
            trial.add(i, true, redirects)
        }
        if trial.picks.len() > req.max_items {
            state.omit(h.doc, "item_limit");
            continue;
        }
        let mut fits = can_admit(&trial);
        if !fits {
            for excerpt in fitter.excerpts(h, &ranked.terms) {
                trial.picks[slot].excerpt = Some(excerpt);
                if can_admit(&trial) {
                    fits = true;
                    break;
                }
            }
        }
        if fits {
            accepted.push((h.doc, state.picks));
            state = trial;
        } else {
            state.omit(h.doc, "budget");
        }
    }
    loop {
        if state.picks.is_empty() && !ranked.hits.is_empty() {
            return Err(if any_valid {
                too_small()
            } else {
                Error::required("No matching group has all required evidence.")
            });
        }
        if let Some(output) = fitter.fit(&state) {
            return Ok(output);
        }
        if reserve.is_none() && !state.omitted.is_empty() {
            return admit(fitter, ranked, required, Some(&state.omitted));
        }
        let Some((i, previous)) = accepted.pop() else {
            return Err(too_small());
        };
        state.picks = previous;
        state.omit(i, "budget");
    }
}
