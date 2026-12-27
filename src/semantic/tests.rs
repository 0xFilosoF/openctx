//! The ordinary suites inject deterministic embeddings and never need a native runtime.

use {
    super::{
        passages::{self, Encoder, Row},
        *,
    },
    crate::{
        Workspace, packet,
        retrieval::{self, Purpose, Strategy},
    },
    std::{
        cell::{Cell, RefCell},
        fs,
    },
    tempfile::TempDir,
};

fn document(dir: &Path, id: &str, fields: &str, text: &str) {
    fs::write(
        dir.join("knowledge").join(format!("{id}.md")),
        format!("---\ntype: Rule\n{fields}---\n{text}\n"),
    )
    .unwrap();
}

fn fixture() -> (TempDir, Workspace) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("openctx.toml"),"schema=1\n[[bundles]]\nalias='local'\nroot='knowledge'\n[[bundles]]\nalias='outside'\nroot='other'\n").unwrap();
    fs::create_dir(root.join("knowledge")).unwrap();
    fs::create_dir(root.join("other")).unwrap();
    fs::write(
        root.join("other/hidden.md"),
        "---\ntype: Rule\n---\nperfect\n",
    )
    .unwrap();
    document(
        root,
        "alpha",
        "x-openctx-paths: ['src/**']\nx-openctx-requires: ['/first.md']\n",
        "ordinary duplicate",
    );
    document(
        root,
        "beta",
        "x-openctx-roles: [backend]\n",
        "ordinary duplicate",
    );
    document(root, "first", "", "old ledger");
    document(root, "draft", "status: draft\n", "perfect");
    document(root, "stale", "stale_after: 2020-01-01\n", "perfect");
    document(
        root,
        "retired",
        "status: deprecated\nsuperseded_by: '/alpha.md'\n",
        "perfect",
    );
    document(
        root,
        "broken",
        "status: deprecated\nsuperseded_by: '/absent.md'\n",
        "perfect",
    );
    document(
        root,
        "long",
        "",
        &format!(
            "# Intro\n\n{}\n\n## Target\n\nperfect evidence\n\n## End\n\n{}",
            "東京".repeat(900),
            "other ".repeat(1200)
        ),
    );
    let ws = Workspace::open(root).unwrap();
    (dir, ws)
}

fn request(index: &Index, task: &str, required: &[&str]) -> Resolved {
    crate::app::decode(
        &json!({"schema":"request.v2","retrieval":"semantic",
        "task":task,"required":required,"only":["local"],"role":"backend",
        "explain":true,"format":"json"})
        .to_string(),
    )
    .unwrap()
    .resolve(
        &index.config,
        instant("2026-12-01T00:00:00Z").unwrap(),
        None,
    )
    .unwrap()
}

#[derive(Default)]
struct FixtureEncoder {
    inputs: RefCell<Vec<String>>,
    invalid: Option<Vec<f32>>,
}

impl Encoder for FixtureEncoder {
    fn encode(&self, text: &str) -> Result<Vec<i64>> {
        self.inputs.borrow_mut().push(text.to_owned());
        let code = if text.contains("perfect")
            || text.starts_with("query: ") && !text.contains("unrelated")
        {
            1
        } else if text.contains("duplicate") {
            2
        } else if text.starts_with("query: ") {
            3
        } else {
            4
        };
        Ok(vec![code; text.chars().count()])
    }

    fn embed(&mut self, tokens: &[i64]) -> Result<Vec<f32>> {
        assert_eq!((tokens[0], tokens[tokens.len() - 1]), (0, 2));
        assert!(tokens.len() <= MAX_TOKENS);
        if let Some(invalid) = self.invalid.take() {
            return Ok(invalid);
        }
        let mut v = vec![0.; DIM];
        match tokens[1] {
            1 => v[0] = 1.,
            2 => {
                v[0] = 2.;
                v[1] = 1.;
            }
            3 => v[2] = 1.,
            _ => v[3] = 1.,
        }
        Ok(v)
    }
}

struct Fake {
    rows: Vec<Row>,
    calls: Cell<usize>,
}

impl Fake {
    fn new(index: &Index) -> Self {
        Self {
            rows: passages::build(index, &mut FixtureEncoder::default()).unwrap(),
            calls: Cell::new(0),
        }
    }
}

impl Provider for Fake {
    fn discover(
        &self,
        index: &Index,
        text: &str,
        eligible: &[bool],
    ) -> Result<Vec<(usize, Support)>> {
        self.calls.set(self.calls.get() + 1);
        passages::search(
            index,
            &mut FixtureEncoder::default(),
            &self.rows,
            text,
            eligible,
            MIN_SCORE,
        )
    }
}

fn deliver(index: &Index, req: &Resolved, provider: &dyn Provider) -> Result<packet::Rendered> {
    req.verify(&index.snapshot)?;
    let ranked = retrieval::rank(index, req, Strategy::Full, Purpose::Packet, Some(provider))?;
    packet::pack(index, req, &ranked)
}

#[test]
fn bounded_unicode_passages_preserve_headings_offsets_and_the_best_range() {
    let (_dir, ws) = fixture();
    let index = &ws.index;
    let mut encoder = FixtureEncoder::default();
    let rows = passages::build(index, &mut encoder).unwrap();
    assert!(rows.len() > 20);
    assert!(
        encoder
            .inputs
            .borrow()
            .iter()
            .all(|s| s.starts_with("passage: "))
    );
    assert!(
        encoder
            .inputs
            .borrow()
            .iter()
            .any(|s| s.contains("# Intro\n東京"))
    );
    for row in &rows {
        assert!(
            !index.docs[row.doc].body.text[row.start..row.end]
                .trim()
                .is_empty()
        );
        assert_ne!(index.docs[row.doc].status, "deprecated");
    }
    let fake = Fake {
        rows,
        calls: Cell::new(0),
    };
    let mut req = request(index, "тест", &[]);
    let ranked = retrieval::rank(
        index,
        &req,
        Strategy::Full,
        Purpose::Search { audit: false },
        Some(&fake),
    )
    .unwrap();
    let ids: Vec<_> = ranked
        .hits
        .iter()
        .map(|h| index.docs[h.doc].id.as_str())
        .collect();
    assert_eq!(ids, ["local:long", "local:alpha", "local:beta"]);
    let top = &ranked.hits[0];
    assert_eq!(top.reasons(false), ["semantic"]);
    assert_eq!(top.score(), 1_000_000);
    assert_eq!(ranked.hits[1].score(), ranked.hits[2].score());
    assert_eq!(ranked.hits[1].score(), 894_427);
    assert_eq!(top.explain()["lexical_micros"], 0);
    req.max_items = 1;
    req.budget.limit = 2000;
    let rendered = deliver(index, &req, &fake).unwrap();
    assert!(rendered.bytes.ends_with('\n'));
    assert!(rendered.bytes.len() <= 2000);
    assert!(rendered.full_ids.is_empty());
    let v: Value = serde_json::from_str(&rendered.bytes).unwrap();
    let item = &v["items"][0];
    assert_eq!(item["lines"], item["semantic"]["lines"]);
    assert_eq!(item["text"], "## Target\n\nperfect evidence");
    assert_eq!(v["ranking"], "cosine-v1");
    assert_eq!(v["retrieval"]["provider_fingerprint"], fingerprint());
    assert_eq!(v["retrieval"]["threshold_revision"], THRESHOLD);
    req.format = Format::Md;
    let md = deliver(index, &req, &fake).unwrap();
    assert!(md.bytes.len() <= 2000 && md.bytes.contains("perfect evidence"));
    assert!(md.bytes.contains(&fingerprint()));
    assert_eq!(fake.calls.get(), 3);
}

#[test]
fn eligibility_precedes_ranking_and_a_valid_query_can_be_empty() {
    let (_dir, ws) = fixture();
    let index = &ws.index;
    let fake = Fake::new(index);
    let mut req = request(index, "unrelated", &[]);
    let empty = deliver(index, &req, &fake).unwrap();
    assert!(empty.ids.is_empty());
    assert_eq!(empty.outcome, "empty");
    req.task = "long query ".repeat(500);
    req.policy.min_trust = Trust::HumanReviewed;
    assert!(deliver(index, &req, &fake).unwrap().ids.is_empty());
    req.policy.min_trust = Trust::Unverified;
    req.max_items = 1;
    assert_eq!(deliver(index, &req, &fake).unwrap().ids, ["local:long"]);
    req.only = ["outside".into()].into();
    assert_eq!(deliver(index, &req, &fake).unwrap().ids, ["outside:hidden"]);
}

#[test]
fn required_evidence_and_lookup_routes_are_resolved_without_a_model() {
    let (_dir, ws) = fixture();
    let index = &ws.index;
    let fake = Fake::new(index);
    for id in [
        "local:missing",
        "local:broken",
        "local:draft",
        "outside:hidden",
    ] {
        let req = request(index, "unknown", &[id]);
        assert_eq!(
            deliver(index, &req, &fake).err().unwrap().code,
            "REQUIRED_UNAVAILABLE"
        );
    }
    let mut req = request(index, "unknown", &["local:alpha"]);
    req.max_items = 1;
    assert_eq!(
        deliver(index, &req, &fake).err().unwrap().code,
        "BUDGET_TOO_SMALL"
    );
    req.max_items = 8;
    req.budget.limit = 512;
    assert_eq!(
        deliver(index, &req, &fake).err().unwrap().code,
        "BUDGET_TOO_SMALL"
    );
    req.expect_snapshot = Some("a".repeat(64));
    assert_eq!(
        deliver(index, &req, &fake).err().unwrap().code,
        "SNAPSHOT_MISMATCH"
    );
    for task in ["local:alpha", "local:missing", "alpha"] {
        deliver(index, &request(index, task, &[]), &fake).unwrap();
    }
    let redirected = deliver(index, &request(index, "", &["local:retired"]), &fake).unwrap();
    assert_eq!(redirected.full_ids, ["local:alpha", "local:first"]);
    let mut required = request(index, "", &["local:alpha"]);
    assert_eq!(
        deliver(index, &required, &fake).unwrap().full_ids,
        ["local:alpha", "local:first"]
    );
    required.paths.insert("src/code.rs".into());
    required.task = "unknown".into();
    deliver(index, &required, &fake).unwrap();
    assert_eq!(fake.calls.get(), 0);
    let optional = deliver(index, &request(index, "unrelated", &["local:alpha"]), &fake).unwrap();
    assert_eq!(optional.full_ids, ["local:alpha", "local:first"]);
    assert_eq!(fake.calls.get(), 1);
}

#[test]
fn reject_zero_nonfinite_and_malformed_vectors_at_both_boundaries() {
    let (_dir, ws) = fixture();
    for invalid in [
        vec![],
        vec![0.; DIM],
        vec![1.; DIM - 1],
        vec![1.; DIM + 1],
        vec![f32::NAN; DIM],
        vec![f32::INFINITY; DIM],
    ] {
        assert!(passages::check_unit(&invalid).is_err());
        let mut encoder = FixtureEncoder {
            invalid: Some(invalid.clone()),
            ..FixtureEncoder::default()
        };
        assert!(passages::build(&ws.index, &mut encoder).is_err());
        encoder.invalid = Some(invalid);
        assert!(
            passages::search(&ws.index, &mut encoder, &[], "anything", &[], MIN_SCORE).is_err()
        );
    }
}

#[cfg(feature = "tokenizer")]
#[test]
fn token_budget_counts_route_citations_and_final_newline() {
    let (_dir, ws) = fixture();
    let mut req = request(&ws.index, "multilingual", &[]);
    req.budget = Budget {
        unit: "tokens",
        limit: 700,
        tokenizer: Some("cl100k_base"),
    };
    let rendered = deliver(&ws.index, &req, &Fake::new(&ws.index)).unwrap();
    assert!(rendered.size <= 700);
    assert_eq!(rendered.size, packet::measure(req.budget, &rendered.bytes));
    assert!(rendered.bytes.contains("cosine_micros"));
}
