//! Score candidates and retain the signals needed to explain each match.

use {
    super::*,
    crate::{
        index::{Terms, query},
        semantic::{Provider, Route, Support},
    },
};

/// Compare the full selection policy with the lexical baseline on the same index.
#[derive(Clone, Copy, Debug, Eq, PartialEq, clap::ValueEnum, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Strategy {
    Full,
    Lexical,
}

/// Ranking signals for one document before the packet budget is applied.
#[derive(Default, Debug)]
pub(crate) struct Hit {
    pub doc: usize,
    pub required: bool,
    lexical: f64,
    exact: bool,
    pub patterns: Vec<String>,
    role: bool,
    trust: f64,
    /// Qualified IDs of direct matches that contributed a graph boost.
    pub parents: BTreeSet<String>,
    pub terms: Vec<String>,
    pub redirects: Vec<String>,
    pub support: Option<Support>,
}

/// Round scores to millionths for sorting and wire output.
pub(crate) fn micros(score: f64) -> u64 {
    (score * 1_000_000.0).round() as u64
}
impl Hit {
    /// Keep the component order aligned with the reason labels and explanation fields.
    fn weights(&self) -> [f64; 6] {
        if self.support.is_some() {
            return [0.; 6];
        }
        [
            self.lexical,
            if self.exact { 1. } else { 0. },
            if self.patterns.is_empty() { 0. } else { 2. },
            if self.role { 0.5 } else { 0. },
            self.trust,
            if self.parents.is_empty() { 0. } else { 0.25 },
        ]
    }

    /// Sum the unrounded weights before converting the total to millionths.
    pub fn score(&self) -> u64 {
        self.support
            .as_ref()
            .map_or_else(|| micros(self.weights().iter().sum()), |s| s.cosine_micros)
    }

    /// Rank mandatory documents first, then exact names and path matches, then the rest,
    /// each by total score. BM25 has no upper bound, so fixed weights alone cannot keep
    /// a rule for the changed files above unrelated text matches.
    fn priority(&self) -> (bool, bool, bool, u64) {
        let named = self.exact || !self.patterns.is_empty();
        (self.required, named, self.support.is_some(), self.score())
    }

    /// Label positive signals and include mandatory status assigned during packet fitting.
    pub fn reasons(&self, required: bool) -> Vec<&'static str> {
        let mut reasons = Vec::new();
        if required {
            reasons.push("required")
        }
        if self.support.is_some() {
            reasons.push("semantic");
        }
        for (signal, weight) in ["lexical", "exact", "path", "role", "trust", "graph"]
            .into_iter()
            .zip(self.weights())
        {
            if weight > 0. {
                reasons.push(signal)
            }
        }
        reasons
    }

    /// Expose matched terms, path globs and individually rounded score components.
    pub fn explain(&self) -> Value {
        let [lexical, exact, path, role, trust, graph] = self.weights().map(micros);
        let mut v = json!({"terms":self.terms,"patterns":self.patterns,"lexical_micros":lexical,"exact_micros":exact,"path_micros":path,"role_micros":role,"trust_micros":trust,"graph_micros":graph});
        if !self.parents.is_empty() {
            v["parents"] = json!(self.parents)
        }
        v
    }

    /// Determine whether a document can seed expansion. Trust and role alone cannot seed it.
    pub(crate) fn seed(&self) -> bool {
        self.required || self.direct() || self.support.is_some()
    }

    /// A mandatory ID alone does not count as an independent discovery match.
    fn direct(&self) -> bool {
        self.lexical > 0. || self.exact || !self.patterns.is_empty()
    }
}

/// Ordered candidates, counts of excluded matches and query terms for excerpt selection.
pub(crate) struct Ranked {
    pub hits: Vec<Hit>,
    pub gaps: BTreeMap<&'static str, usize>,
    pub terms: Terms,
    pub groups: Groups,
    pub route: Option<Route>,
}

impl Ranked {
    pub fn no_match(&self) -> Error {
        match &self.route {
            Some(route) => Error::no_match().details(json!({"retrieval":route})),
            None => Error::no_match(),
        }
    }
}

/// Search returns direct candidates only, even when the workspace enables link expansion.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    Search { audit: bool },
    Packet,
}

/// Resolve obligations, generate candidates and expand the optional graph in that order.
pub(crate) fn rank(
    index: &Index,
    req: &Resolved,
    strategy: Strategy,
    purpose: Purpose,
    provider: Option<&dyn Provider>,
) -> Result<Ranked> {
    req.check_scope()?;
    let full = strategy == Strategy::Full;
    let excluded = exclusions(
        index,
        req,
        matches!(purpose, Purpose::Search { audit: true }),
    );
    let groups = required_groups(index, req)?;
    let (normalized, mut terms) = query(&req.task);
    let mut gaps = BTreeMap::new();
    let mut docs = Vec::with_capacity(index.docs.len());
    for (i, d) in index.docs.iter().enumerate() {
        let mut hit = Hit {
            doc: i,
            ..Hit::default()
        };
        if let Some(group) = groups.get(&i) {
            hit.required = true;
            hit.redirects.clone_from(&group.redirects);
        }
        if full && req.includes(&d.alias) {
            if excluded[i] != Some("deprecated") && !req.paths.is_empty() {
                hit.patterns = d.matched(&req.paths);
            }
            hit.role = req.role.as_ref().is_some_and(|r| d.roles.contains(r));
            hit.trust = match d.trust(req.as_of) {
                Trust::HumanReviewed => 0.2,
                Trust::MachineConfirmed => 0.1,
                Trust::Unverified => 0.,
            };
        }
        docs.push(hit);
    }
    if full {
        exact_matches(index, req, &normalized, &excluded, &mut docs, &mut gaps);
    }
    let mode = req.retrieval.filter(|mode| {
        *mode != Retrieval::Lexical
            && !req.task.trim().is_empty()
            && !qualified(req.task.trim())
            && !index
                .exact
                .get(&normalized)
                .is_some_and(|ids| ids.iter().any(|&i| excluded[i] == Some("deprecated")))
            && !docs
                .iter()
                .any(|h| excluded[h.doc].is_none() && (h.exact || !h.patterns.is_empty()))
    });
    if mode != Some(Retrieval::Semantic) {
        index.bm25(&mut terms, &excluded, |i, word, score| {
            docs[i].lexical += score;
            docs[i].terms.push(word.to_owned());
        });
    }
    for (i, h) in docs.iter().enumerate() {
        if !h.lexical.is_finite() {
            return Err(Error::new(1, "INTERNAL", "Non-finite score."));
        }
        match excluded[i] {
            Some("out_of_scope" | "deprecated") => {}
            Some(reason) if h.seed() || !h.terms.is_empty() => {
                *gaps.entry(reason).or_default() += 1
            }
            _ => {}
        }
    }
    // Decide once, before graph expansion and packet admission. A weak independent
    // BM25 match counts even when it happens to be a mandatory root.
    let attempt = mode.filter(|m| {
        *m == Retrieval::Semantic || !docs.iter().any(|h| excluded[h.doc].is_none() && h.direct())
    });
    let mut ranked = Ranked {
        hits: docs,
        gaps,
        terms,
        groups,
        route: req.retrieval.map(Route::lexical),
    };
    if let Some(mode) = attempt {
        // A fallback may have a shorter lexical receipt when no provider is
        // available. Preflight its mandatory text before attempting discovery,
        // then let the fitter charge the actual route once the result is known.
        if mode == Retrieval::Semantic {
            ranked.route = Some(Route::semantic(mode));
        }
        match discover(index, req, &excluded, provider, &mut ranked) {
            Ok(()) => {
                if mode == Retrieval::Fallback {
                    ranked.route = Some(Route::semantic(mode));
                }
                ranked.terms.clear();
            }
            Err(e) if mode == Retrieval::Fallback && e.code == "SEMANTIC_UNAVAILABLE" => {
                ranked.route = Some(Route::degraded(&e));
            }
            Err(e) => return Err(e),
        }
    }
    let docs = &mut ranked.hits;
    if req.expand && full && purpose == Purpose::Packet {
        let seeds = docs
            .iter()
            .filter(|h| excluded[h.doc].is_none() && h.seed())
            .map(|h| h.doc)
            .collect();
        expand(index, &excluded, docs, seeds);
    }
    docs.retain(|h| excluded[h.doc].is_none() && (h.seed() || !h.parents.is_empty()));
    docs.sort_unstable_by_key(|h| (std::cmp::Reverse(h.priority()), h.doc));
    Ok(ranked)
}

/// Never let a vector replace, outrank or inflate a mandatory group.
fn discover(
    index: &Index,
    req: &Resolved,
    excluded: &[Option<&str>],
    provider: Option<&dyn Provider>,
    ranked: &mut Ranked,
) -> Result<()> {
    let mut eligible: Vec<_> = excluded.iter().map(Option::is_none).collect();
    if !ranked.groups.is_empty() {
        crate::packet::preflight(index, req, ranked)?;
        for (&root, group) in &ranked.groups {
            eligible[root] = false;
            for &dep in group.dependencies.keys() {
                eligible[dep] = false;
            }
        }
    }
    let provider =
        provider.ok_or_else(|| Error::usage("Vector retrieval requires a workspace provider."))?;
    for (doc, support) in provider.discover(index, &req.task, &eligible)? {
        if eligible.get(doc) == Some(&true) {
            ranked.hits[doc].support = Some(support);
        }
    }
    Ok(())
}

/// Follow exact aliases without broadening the caller's scope.
fn exact_matches(
    index: &Index,
    req: &Resolved,
    normalized: &str,
    excluded: &[Option<&str>],
    docs: &mut [Hit],
    gaps: &mut BTreeMap<&'static str, usize>,
) {
    let named: BTreeSet<_> = index
        .exact
        .get(normalized)
        .into_iter()
        .flatten()
        .chain(index.ids.get(req.task.trim()))
        .copied()
        .collect();
    for i in named {
        let (target, chain) = match excluded[i] {
            Some("out_of_scope") => continue,
            Some("deprecated") => match redirect(index, i) {
                Ok(current) => current,
                Err(reason) => {
                    *gaps.entry(reason).or_default() += 1;
                    continue;
                }
            },
            _ => (i, Vec::new()),
        };
        docs[target].exact = true;
        if docs[target].redirects.is_empty() {
            docs[target].redirects = chain;
        }
    }
}

/// Expand one bounded hop from mandatory roots and the top 32 optional matches.
fn expand(index: &Index, excluded: &[Option<&str>], docs: &mut [Hit], mut seeds: Vec<usize>) {
    seeds.sort_unstable_by_key(|&i| (std::cmp::Reverse(docs[i].priority()), i));
    let mut optional = 0;
    for i in seeds {
        if !docs[i].required {
            optional += 1;
            if optional > 32 {
                continue;
            }
        }
        for target in index.docs[i].edges.iter().take(128) {
            let Ok((j, chain)) = redirect(index, index.ids[target]) else {
                continue;
            };
            if i == j || excluded[j].is_some() {
                continue;
            }
            let h = &mut docs[j];
            if h.seed() || h.role {
                h.parents.insert(index.docs[i].id.clone());
                if h.redirects.is_empty() {
                    h.redirects = chain
                }
            }
        }
    }
}
