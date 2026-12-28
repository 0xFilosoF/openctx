use {
    super::*,
    sha2::{Digest, Sha256},
};

const SPEC: &str = include_str!("../../fixtures/wiki/docs/wiki.toml");
const PERMS: &str = include_str!("../../fixtures/wiki/permissions.toml");
const RETRY: &str = include_str!("../../fixtures/wiki/knowledge/rules/retry.md");
const EXCEPTION: &str = include_str!("../../fixtures/wiki/knowledge/rules/exception.md");
const PAGE: &str = "delivery-retries";

fn wiki() -> TempDir {
    let dir = project();
    let root = dir.path();
    write(root, "docs/wiki.toml", SPEC);
    write(root, "permissions.toml", PERMS);
    write(root, "knowledge/rules/retry.md", RETRY);
    write(root, "knowledge/rules/exception.md", EXCEPTION);
    dir
}

fn hash(data: &str) -> String {
    hex::encode(Sha256::digest(data))
}

fn invoke(root: &Path, verb: &str, args: &[&str], exit: i32) -> Value {
    let mut flags = vec![
        "wiki",
        verb,
        "--permissions",
        "permissions.toml",
        "--as-of",
        CLOCK,
    ];
    flags.extend_from_slice(args);
    response(root, &flags, exit)
}

fn plan(root: &Path) -> Value {
    invoke(root, "plan", &["--page", PAGE, "--locale", "en"], 0)
}

fn draft(root: &Path) -> Value {
    let value = invoke(root, "draft", &["--page", PAGE, "--locale", "en"], 0);
    write(root, "draft.json", &value.to_string());
    value
}

fn validate(root: &Path, candidate: &Value, exit: i32) -> Value {
    write(root, "writer.json", &candidate.to_string());
    invoke(root, "validate", &["--draft", "writer.json"], exit)
}

#[test]
fn separate_audiences_sorted_locales_cited_translation_and_no_source_edits() {
    let dir = wiki();
    let root = dir.path();
    let report = invoke(root, "plan", &[], 0);
    let pages = &report["pages"];
    assert_eq!(report, invoke(root, "plan", &[], 0));
    assert_eq!(pages[0]["id"], "delivery-code");
    assert_eq!(pages[1]["locale"], "en");
    assert_eq!(pages[2]["locale"], "fr");
    assert!(pages[0].to_string().contains("delivery-job"));
    assert!(!pages[1].to_string().contains("delivery-job"));
    assert!(!plan(root).to_string().contains("delivery-job"));
    let support = draft(root);
    assert_eq!(support["sections"].as_array().unwrap().len(), 2);
    assert!(
        support["sections"][0]["markdown"]
            .as_str()
            .unwrap()
            .starts_with("**Keep the original event ID")
    );
    assert_eq!(support["claims"][0]["source_lines"], json!([8, 8]));
    assert_eq!(validate(root, &support, 0)["requires_human_review"], true);
    let mut fr = invoke(root, "draft", &["--page", PAGE, "--locale", "fr"], 0);
    fr["sections"][0]["markdown"] =
        json!("**Conservez l’identifiant d’origine.** Réutilisez par exemple \u{60}evt-42\u{60}.");
    assert_eq!(validate(root, &fr, 0)["valid"], true);
    assert_eq!(
        fs::read_to_string(root.join("knowledge/rules/retry.md")).unwrap(),
        RETRY
    );
    assert_eq!(
        fs::read_dir(root.join("knowledge/rules")).unwrap().count(),
        2
    );
}

#[test]
fn required_facts_denials_and_duplicate_routes_fail_closed() {
    let dir = wiki();
    let root = dir.path();
    let none = ok(root, &["wiki", "plan"]);
    assert!(!none.to_string().contains("evt-42"));
    assert_eq!(
        none["pages"][0]["blockers"][0]["reason"],
        "restricted_source"
    );
    let changed = |spec: &str, perms: &str| {
        write(root, "docs/wiki.toml", spec);
        write(root, "permissions.toml", perms);
        plan(root)["pages"][0].clone()
    };
    let grant = PERMS.replacen("Support engineers", "Engineers", 1);
    let optional = SPEC.replacen(
        "required = true\nsources = [\"local:rules/exception\"]",
        "required = false\nsources = [\"local:rules/exception\"]",
        1,
    );
    let denied = changed(SPEC, &grant);
    assert_eq!(denied["blockers"][0]["reason"], "restricted_source");
    assert!(!denied.to_string().contains("evt-42"));
    let skipped = changed(&optional, &grant);
    assert_eq!(skipped["sections"][1]["omitted"], "restricted_source");
    assert_eq!(skipped["blockers"], json!([]));
    assert_eq!(draft(root)["sections"].as_array().unwrap().len(), 1);
    let missing = changed(
        &SPEC.replacen("New delivery", "Untested decision", 1),
        PERMS,
    );
    assert_eq!(missing["blockers"][0]["reason"], "missing_fact");
    let conflict=changed(SPEC,&PERMS.replacen("\"New delivery\" = \"new-id\"","\"New delivery\" = \"new-id\", \"Which identifier stays the same across attempts\" = \"other\"",1));
    assert_eq!(conflict["blockers"][0]["reason"], "conflicting_facts");
    let dup = changed(
        &SPEC.replacen("engineering/delivery", "operations/retry-delivery", 1),
        PERMS,
    );
    assert_eq!(dup["blockers"][0]["reason"], "duplicate_destination");
    assert_eq!(
        invoke(root, "draft", &["--page", PAGE, "--locale", "en"], 5)["code"],
        "WIKI_BLOCKED"
    );
    let invalid = changed(SPEC, &PERMS.replacen("[8, 8]", "[3, 5]", 1));
    assert_eq!(invalid["blockers"][0]["reason"], "invalid_range");
    fs::remove_file(root.join("knowledge/rules/exception.md")).unwrap();
    let no_rule = changed(SPEC, PERMS);
    assert_eq!(no_rule["blockers"][0]["reason"], "missing_source");
}

#[test]
fn a_link_never_authorizes_a_prerequisite_or_replacement() {
    let dir = wiki();
    let root = dir.path();
    for (field, reason) in [
        (
            "x-openctx-requires: [/rules/exception.md]\n",
            "restricted_dependency",
        ),
        ("stale_after: '2021-01-01'\n", "stale"),
        ("status: draft\n", "draft"),
        (
            "status: deprecated\nsuperseded_by: /rules/exception.md\n",
            "restricted_replacement",
        ),
        ("", "trust"),
    ] {
        let doc = if field.is_empty() {
            RETRY.replace("human:fixture", "machine:fixture")
        } else {
            RETRY.replace("status: stable\n", field)
        };
        write(root, "knowledge/rules/retry.md", &doc);
        write(
            root,
            "permissions.toml",
            &PERMS.replace(&hash(RETRY), &hash(&doc)),
        );
        let result = plan(root);
        assert_eq!(
            result["pages"][0]["blockers"][0]["reason"], reason,
            "{result}"
        );
        assert!(!result.to_string().contains("evt-42"));
    }
}

#[test]
fn every_line_and_required_fact_needs_a_current_section_citation() {
    let dir = wiki();
    let root = dir.path();
    let good = draft(root);
    for (pointer, value) in [
        ("/sections/1/id", json!("decision")),
        ("/sections/0/id", json!("local-notes")),
        ("/sections/0/markdown", json!("A claim.\nAn uncited claim.")),
        (
            "/sections/0/markdown",
            json!("<!-- openctx:start local-notes -->"),
        ),
        ("/sections/0/markdown", json!("local:rules/retry")),
        (
            "/sections/0/markdown",
            json!("Paste the internal logs here."),
        ),
        ("/sections/0/markdown", json!("[unsafe](javascript:bad)")),
        ("/claims/0/section", json!("local-notes")),
        ("/claims/0/facts", json!([])),
        ("/claims/0/lines", json!([0, 2])),
        ("/claims/0/source_lines", json!([8, 10])),
        ("/claims/0/sha256", json!("a".repeat(64))),
        ("/claims/0/source", json!("local:rules/exception")),
    ] {
        let mut bad = good.clone();
        *bad.pointer_mut(pointer).unwrap() = value;
        assert_eq!(
            validate(root, &bad, 5)["code"],
            "INVALID_WIKI_DRAFT",
            "{bad}"
        );
    }
    write(
        root,
        "docs/wiki.toml",
        &SPEC.replace("Team notes", "Local notes"),
    );
    assert_eq!(validate(root, &good, 6)["code"], "STALE_WIKI_DRAFT");
    write(root, "docs/wiki.toml", SPEC);
    write(root, "permissions.toml", &format!("{PERMS}\n"));
    assert_eq!(validate(root, &good, 6)["code"], "STALE_WIKI_DRAFT");
    write(root, "knowledge/mapping.toml", SPEC);
    invoke(root, "plan", &["--spec", "knowledge/mapping.toml"], 2);
    write(
        root,
        "knowledge/rules/retry.md",
        &RETRY.replace("evt-42", "evt-24"),
    );
    let stale = plan(root);
    assert!(!stale.to_string().contains("evt-24"));
    assert_eq!(stale["pages"][0]["blockers"][0]["reason"], "changed_source");
    validate(root, &good, 5);
}

fn empty() -> Value {
    json!({"schema":"wiki-live.v1","path":"operations/retry-delivery","locale":"en","state":"absent"})
}

fn live(markdown: &str, revision: &str) -> Value {
    json!({"schema":"wiki-live.v1","state":"present","path":"operations/retry-delivery","locale":"en",
        "remote_id":"synthetic","title":"Retry a delivery","revision":revision,"markdown":markdown,"sha256":hash(markdown)})
}

fn reconcile(root: &Path, base: Option<&Value>, current: &Value, create: bool) -> Value {
    let mut args = vec!["--draft", "draft.json", "--current", "live.json"];
    write(root, "live.json", &current.to_string());
    if let Some(base) = base {
        write(root, "base.json", &base.to_string());
        args.extend(["--base", "base.json"]);
    }
    if create {
        args.push("--create");
    }
    invoke(root, "reconcile", &args, 0)
}

fn baseline(root: &Path) -> Value {
    draft(root);
    let initial = reconcile(root, None, &empty(), true);
    assert_eq!(initial["operation"], "create");
    let markdown = initial["candidate"]["markdown"].as_str().unwrap();
    assert!(!markdown.contains("local:"));
    assert!(!markdown.contains("score_micros"));
    assert_eq!(
        initial["presentation"]["links"],
        json!(["#which-id-to-use"])
    );
    json!({"schema":"wiki-baseline.v1","remote_id":"synthetic","revision":"r1","published":initial["candidate"]})
}

fn change_rule(root: &Path) {
    let revised = RETRY.replace("evt-42", "evt-76");
    write(root, "knowledge/rules/retry.md", &revised);
    write(
        root,
        "permissions.toml",
        &PERMS.replace(&hash(RETRY), &hash(&revised)),
    );
    draft(root);
}

#[test]
fn three_way_reconciliation_keeps_current_editor_bytes_and_surrounding_copy() {
    let dir = wiki();
    let root = dir.path();
    let base = baseline(root);
    let md = base["published"]["markdown"].as_str().unwrap();
    let edit = format!(
        "Local introduction.\n\n{}\nAdditional notes.\n",
        md.replace(
            "## Team notes",
            "## Team notes\n\nA note with  two spaces.  \nNext line."
        )
    );
    let now = live(&edit, "r2");
    let review = |current: &Value| reconcile(root, Some(&base), current, false);
    assert_eq!(review(&now)["operation"], "skip");
    change_rule(root);
    let update = review(&now);
    assert_eq!(update["operation"], "patch");
    assert_eq!(update["changes"][2]["action"], "preserve");
    assert_eq!(update["expected_revision"], "r2");
    let expected = edit.replace("evt-42", "evt-76");
    assert_eq!(update["candidate"]["markdown"], expected);
    assert_eq!(update, review(&now));
    let after = live(&expected, "r3");
    assert_eq!(review(&after)["operation"], "skip");
    let mut next = base.clone();
    next["published"] = update["candidate"].clone();
    next["revision"] = json!("r3");
    assert_eq!(
        reconcile(root, Some(&next), &after, false)["operation"],
        "skip"
    );
}

#[test]
fn human_generated_edits_conflict_and_revocation_withholds_both_alternatives() {
    let dir = wiki();
    let root = dir.path();
    let base = baseline(root);
    let md = base["published"]["markdown"].as_str().unwrap();
    let now = live(&md.replace("evt-42", "editor-only"), "r2");
    let report = || reconcile(root, Some(&base), &now, false);
    let manual = report();
    assert_eq!(manual["operation"], "review");
    assert_eq!(manual["reasons"], json!(["edited_generated_section"]));
    assert_eq!(manual["candidate"], Value::Null);
    change_rule(root);
    let both = report();
    assert_eq!(both["reasons"], json!(["both_changed"]));
    assert!(
        both["conflicts"][0]["current"]
            .as_str()
            .unwrap()
            .contains("editor-only")
    );
    assert!(
        both["conflicts"][0]["draft"]
            .as_str()
            .unwrap()
            .contains("evt-76")
    );
    write(root, "permissions.toml", "grants=[]\n");
    let withdrawn = report();
    assert_eq!(withdrawn["operation"], "restrict");
    assert_eq!(withdrawn["alert_owner"], true);
    assert_eq!(withdrawn["conflicts"], json!([]));
    assert_eq!(withdrawn["owner"], "delivery-team");
    assert!(!withdrawn.to_string().contains("editor-only"));
    assert!(!withdrawn.to_string().contains("evt-"));
}

#[test]
fn require_unoccupied_destination_identity_and_round_trip_markers() {
    let dir = wiki();
    let root = dir.path();
    let base = baseline(root);
    let md = base["published"]["markdown"].as_str().unwrap();
    let now = live(md, "r1");
    assert_eq!(
        reconcile(root, None, &empty(), false)["reasons"][0],
        "explicit_create_required"
    );
    assert_eq!(
        reconcile(root, None, &now, true)["reasons"][0],
        "destination_occupied"
    );
    assert_eq!(
        reconcile(root, None, &now, false)["reasons"][0],
        "adopt_page"
    );
    let review = |current: &Value| reconcile(root, Some(&base), current, false);
    assert_eq!(review(&empty())["reasons"][0], "restore_page");
    let mut deleted = empty();
    deleted["state"] = json!("deleted");
    assert_eq!(review(&deleted)["reasons"][0], "restore_page");
    for (field, val, reason) in [
        ("path", "moved", "relocate_page"),
        ("locale", "fr", "relocate_page"),
        ("remote_id", "other", "adopt_page"),
        ("title", "New", "review_title"),
        ("sha256", "bad", "invalid_live_record"),
    ] {
        let mut bad = now.clone();
        bad[field] = json!(val);
        assert_eq!(review(&bad)["reasons"][0], reason);
    }
    for text in [
        md.replace("<!-- openctx:end decision -->", ""),
        md.replace("openctx:end decision", "openctx:end exception"),
        format!("{md}<!-- openctx:start extra -->\n"),
        format!("\x60\x60\x60\n{md}\x60\x60\x60\n"),
    ] {
        let blocked = review(&live(&text, "r2"));
        assert_eq!(blocked["reasons"][0], "ambiguous_markers");
        assert_eq!(blocked["candidate"], Value::Null);
    }
    let mut bad = base.clone();
    bad["published"]["sections"][0]["sha256"] = json!("0".repeat(64));
    assert_eq!(
        reconcile(root, Some(&bad), &now, false)["reasons"][0],
        "invalid_baseline"
    );
    write(
        root,
        "docs/wiki.toml",
        &SPEC.replace("Team notes", "Other notes"),
    );
    assert_eq!(review(&now)["reasons"][0], "refresh_draft");
}
