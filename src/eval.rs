//! Evaluate retrieval on a fixed snapshot using labeled JSON Lines cases.
//!
//! Measure relevance before packet fitting and check mandatory and forbidden IDs
//! after fitting. This separates ranking errors from losses caused by the budget.

use {
    crate::{
        domain::*,
        index::Index,
        packet,
        retrieval::{self, Strategy},
    },
    serde::Deserialize,
    std::collections::{BTreeMap, BTreeSet},
};

/// A request, a fixed evaluation clock and the expected evidence and outcome.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    schema: String,
    id: String,
    as_of: String,
    request: Request,
    relevant: Vec<String>,
    must_include: Vec<String>,
    forbidden: Vec<String>,
    outcome: String,
}
impl Case {
    /// Check the case schema, identifiers and expected outcome before running a trial.
    fn validate(&self) -> bool {
        let success = matches!(self.outcome.as_str(), "ok" | "partial");
        self.schema == "eval-case.v1"
            && !self.id.trim().is_empty()
            && !self.id.chars().any(char::is_control)
            && (success
                || matches!(
                    self.outcome.as_str(),
                    "empty"
                        | "REQUIRED_UNAVAILABLE"
                        | "BUDGET_TOO_SMALL"
                        | "SNAPSHOT_MISMATCH"
                        | "NO_MATCH"
                ))
            && success != self.relevant.is_empty()
            && (success || self.must_include.is_empty())
            && self
                .relevant
                .iter()
                .chain(&self.must_include)
                .all(|id| qualified(id) && !self.forbidden.contains(id))
            && self.forbidden.iter().all(|id| qualified(id))
    }
}

/// An accumulated score and sample count. An empty sample has no defined mean.
#[derive(Default)]
struct Ratio {
    sum: f64,
    count: usize,
}
impl Ratio {
    fn add(&mut self, score: f64) {
        self.sum += score;
        self.count += 1;
    }
    fn record(&mut self, yes: bool) {
        self.add(if yes { 1. } else { 0. })
    }
    fn value(&self) -> Option<f64> {
        (self.count > 0).then(|| self.sum / self.count as f64)
    }
    fn json(&self) -> Value {
        json!({"numerator":self.sum,"denominator":self.count,"value":self.value()})
    }
}

/// Quality and integrity measurements for one strategy or case slice.
#[derive(Default)]
struct Metrics {
    hit: Ratio,
    mrr: Ratio,
    coverage: Ratio,
    full_coverage: Ratio,
    forbidden: Ratio,
    negative: Ratio,
    budget: Ratio,
    repeat: Ratio,
    outcomes: Ratio,
}
impl Metrics {
    fn json(&self) -> Value {
        json!({"hit_at_3":self.hit.json(),"mrr_at_10":self.mrr.json(),"mandatory_coverage":self.coverage.json(),
        "mandatory_full_coverage":self.full_coverage.json(),"mandatory_application":Ratio::default().json(),
        "forbidden_exposure":self.forbidden.json(),"negative_precision":self.negative.json(),"budget_integrity":self.budget.json(),
        "repeatability":self.repeat.json(),"outcomes":self.outcomes.json()})
    }

    /// Check sample sizes, quality thresholds, exposure and expected outcomes for the gate.
    fn issues(&self) -> Vec<&'static str> {
        let mut issues = Vec::new();
        if self.hit.count < 10 {
            issues.push("need_ten_positives")
        }
        if self.negative.count < 10 {
            issues.push("need_ten_negatives")
        }
        for (name, metric, threshold) in [
            ("hit_at_3", &self.hit, 0.85),
            ("mrr_at_10", &self.mrr, 0.70),
            ("mandatory_coverage", &self.coverage, 1.),
            ("mandatory_full_coverage", &self.full_coverage, 1.),
            ("negative_precision", &self.negative, 0.90),
            ("budget_integrity", &self.budget, 1.),
            ("repeatability", &self.repeat, 1.),
        ] {
            if metric.value().is_none_or(|v| v < threshold) {
                issues.push(name)
            }
        }
        if self.forbidden.value() != Some(0.) {
            issues.push("forbidden_exposure")
        }
        if self.outcomes.sum < self.outcomes.count as f64 {
            issues.push("unexpected_outcomes")
        }
        issues
    }

    /// Update only the measurements applicable to this case and its observed outcome.
    fn record(&mut self, case: &Case, run: &Trial) {
        if !case.relevant.is_empty() {
            self.hit.record(run.position.is_some_and(|rank| rank <= 3));
            self.mrr.add(
                run.position
                    .filter(|&n| n <= 10)
                    .map_or(0., |n| 1. / n as f64),
            );
        }
        if !case.must_include.is_empty() {
            self.coverage.record(run.missing.is_empty());
            self.full_coverage.record(
                case.must_include
                    .iter()
                    .all(|id| run.delivered_full.contains(id)),
            );
        }
        self.forbidden.record(!run.exposed.is_empty());
        if case.outcome == "empty" {
            self.negative.record(run.outcome == "empty")
        }
        if run.size.is_some() {
            self.repeat.record(run.repeatable);
            self.budget.record(run.fits);
        }
        // Empty controls have their own threshold. Unexpected errors always fail.
        if case.outcome != "empty" || run.size.is_none() {
            self.outcomes.record(case.outcome == run.outcome)
        }
    }
}

/// One strategy's ranking, delivered evidence and integrity checks for a case.
struct Trial {
    position: Option<usize>,
    outcome: String,
    delivered: Vec<String>,
    delivered_full: Vec<String>,
    missing: Vec<String>,
    exposed: Vec<String>,
    size: Option<usize>,
    repeatable: bool,
    fits: bool,
    ranked: Vec<String>,
}
impl Trial {
    /// Rank and pack once, then repeat successful trials to compare output bytes.
    fn run(index: &Index, req: &Resolved, case: &Case, strategy: Strategy) -> Self {
        let mut ranked = Vec::new();
        let mut position = None;
        let compute = || {
            req.verify(&index.snapshot)?;
            retrieval::rank(index, req, strategy, retrieval::Purpose::Packet, None)
        };
        let result = compute().and_then(|ranking| {
            ranked = ranking
                .hits
                .iter()
                .take(10)
                .map(|h| index.docs[h.doc].id.clone())
                .collect();
            position = ranking
                .hits
                .iter()
                .position(|h| case.relevant.contains(&index.docs[h.doc].id))
                .map(|n| n + 1);
            packet::pack(index, req, &ranking)
        });
        let (outcome, delivered, delivered_full, size, repeatable, fits) = match result {
            Ok(pkt) => {
                let again = compute().and_then(|r| packet::pack(index, req, &r));
                let repeatable = again.is_ok_and(|second| second.bytes == pkt.bytes);
                let actual = packet::measure(req.budget, &pkt.bytes);
                let fits = actual == pkt.size
                    && actual <= req.budget.limit
                    && pkt.bytes.len() <= MAX_BYTES;
                (
                    pkt.outcome,
                    pkt.ids,
                    pkt.full_ids,
                    Some(actual),
                    repeatable,
                    fits,
                )
            }
            Err(e) => (e.code, vec![], vec![], None, false, false),
        };
        let missing = case
            .must_include
            .iter()
            .filter(|id| !delivered.contains(id))
            .cloned()
            .collect();
        let exposed = case
            .forbidden
            .iter()
            .filter(|id| delivered.contains(id))
            .cloned()
            .collect();
        Self {
            position,
            outcome: outcome.to_owned(),
            delivered,
            delivered_full,
            missing,
            exposed,
            size,
            repeatable,
            fits,
            ranked,
        }
    }

    /// Record per-case failures alongside ranked, missing and exposed IDs.
    fn report(&self, case: &Case) -> Value {
        let mut failures = Vec::new();
        if self.outcome != case.outcome {
            failures.push("outcome")
        }
        if !case.relevant.is_empty() && self.position.is_none_or(|n| n > 3) {
            failures.push("hit_at_3")
        }
        if !self.exposed.is_empty() {
            failures.push("forbidden")
        }
        if !self.missing.is_empty() {
            failures.push("mandatory")
        }
        if self.size.is_some() && !self.repeatable {
            failures.push("repeatability")
        }
        if self.size.is_some() && !self.fits {
            failures.push("budget")
        }
        json!({"outcome":self.outcome,"ranked":self.ranked,"first_relevant":self.position,"delivered":self.delivered,"delivered_full":self.delivered_full,"applied":null,
            "missing":self.missing,"exposed":self.exposed,"size":self.size,"failures":failures})
    }
}

/// Run one strategy or compare lexical and full results on every case.
/// Comparison gates the full strategy and flags newly missing or exposed IDs.
/// A failed enforced gate attaches the report to the returned error.
pub(crate) fn evaluate(
    index: &Index,
    text: &str,
    strategy: Option<Strategy>,
    compare: bool,
    gate: bool,
) -> Result<Value> {
    let strategies = if compare {
        vec![Strategy::Lexical, Strategy::Full]
    } else {
        vec![strategy.unwrap_or(Strategy::Full)]
    };
    let mut ids = BTreeSet::new();
    let mut results = Vec::new();
    let mut metrics = BTreeMap::<&str, Metrics>::new();
    let mut slices = BTreeMap::<&str, BTreeMap<&str, Metrics>>::new();
    let mut regressions = Vec::new();
    for (offset, line) in text.lines().enumerate() {
        let invalid = || {
            Error::new(
                5,
                "EVAL_FAILED",
                format!("Invalid or duplicate eval-case.v1 at line {}.", offset + 1),
            )
            .details(json!({"line":offset+1}))
        };
        let mut case: Case = serde_json::from_str(line).map_err(|_| invalid())?;
        if case.request.schema != "request.v1" || !case.validate() || !ids.insert(case.id.clone()) {
            return Err(invalid());
        }
        let at = instant(&case.as_of).ok_or_else(invalid)?;
        if case
            .request
            .as_of
            .as_deref()
            .is_some_and(|s| instant(s) != Some(at))
        {
            return Err(invalid());
        }
        let req = std::mem::take(&mut case.request)
            .resolve(&index.config, at, None)
            .map_err(|_| invalid())?
            .with_policies(&index.config);
        let slice = if !req.task.trim().is_empty() {
            "task_text"
        } else if !req.paths.is_empty() {
            "path_only"
        } else {
            "required_only"
        };
        let mut reports = json!({});
        let mut baseline: Option<Trial> = None;
        for &s in &strategies {
            let name = if s == Strategy::Lexical {
                "lexical"
            } else {
                "full"
            };
            let trial = Trial::run(index, &req, &case, s);
            metrics.entry(name).or_default().record(&case, &trial);
            slices
                .entry(name)
                .or_default()
                .entry(slice)
                .or_default()
                .record(&case, &trial);
            reports[name] = trial.report(&case);
            if let Some(b) = &baseline
                && (trial.missing.iter().any(|id| !b.missing.contains(id))
                    || trial.exposed.iter().any(|id| !b.exposed.contains(id)))
            {
                regressions.push(case.id.clone())
            }
            if s == Strategy::Lexical {
                baseline = Some(trial);
            }
        }
        results.push(json!({"id":case.id,"expected":case.outcome,"slice":slice,"results":reports}));
    }
    if results.is_empty() {
        return Err(
            Error::new(5, "EVAL_FAILED", "Provide at least one evaluation case.")
                .details(json!({"cases":[]})),
        );
    }
    let mut issues = metrics
        .get("full")
        .or_else(|| metrics.get("lexical"))
        .expect("one strategy")
        .issues();
    if !regressions.is_empty() {
        issues.push("safety_regression")
    }
    let mut scores = json!({});
    for (name, m) in metrics {
        scores[name] = m.json();
        for (slice, group) in &slices[name] {
            scores[name]["slices"][slice] = group.json();
        }
    }
    let report = json!({"schema":"eval.v1","snapshot_id":index.snapshot,"strategies":strategies,"metrics":scores,
        "cases":results,"gate":{"enforced":gate,"passed":issues.is_empty(),"failures":issues,"regressions":regressions}});
    if gate && !issues.is_empty() {
        return Err(Error::new(
            5,
            "EVAL_FAILED",
            "Retrieval gate failed. Inspect per-case results.",
        )
        .details(report));
    }
    Ok(report)
}
