use super::*;

fn evidence(report: &Value, decisions: Value) -> Value {
    json!({"schema":"proposal-evidence.v1","paths":report["paths"],"snapshot_id":report["snapshot_id"],"code_ref":report["code_ref"],"decisions":decisions})
}

fn citation() -> Value {
    json!({"kind":"test","path":"tests/send.rs","label":"reuses_event_id","lines":[13,20]})
}

#[test]
fn proposals_need_citations_and_retain_contrary_evidence() {
    let root = project();
    let cwd = root.path();
    rule(
        cwd,
        "retry",
        "x-openctx-owner: payments\nx-openctx-paths: [src/**]\nx-vendor: keep\n",
        "Original.",
    );
    let original = fs::read(cwd.join("knowledge/retry.md")).unwrap();
    let report = ok(cwd, &["propose", "--path", "./src/send.rs"]);
    assert_eq!(report["code_ref"], Value::Null);
    let rule = &report["proposals"][0];
    assert_eq!(rule["owner"], "payments");
    assert_eq!(rule["source"]["lines"], json!([7, 7]));
    assert_eq!(rule["state"], "needs_evidence");
    assert!(rule["evidence"].is_null());
    let args = &[
        "propose",
        "--as-of",
        CLOCK,
        "--path",
        "src/send.rs",
        "--evidence",
        "case.json",
    ];
    let mut input = evidence(
        &report,
        json!([{
            "id":"local:retry","action":"amend","claim":"Keep one event ID.",
            "citations":[citation(),citation()],
            "contrary":[{"citation":{"kind":"adr","path":"docs/a.md","lines":[3,4],"label":"New IDs"},
                "disposition":"unresolved","reason":"The ADR suggests fresh IDs."}]
        }]),
    );
    let send = |data: &Value, exit| {
        write(cwd, "case.json", &data.to_string());
        response(cwd, args, exit)
    };
    let conflict = send(&input, 0);
    let item = &conflict["proposals"][0];
    assert_eq!(item["state"], "conflict");
    assert_eq!(item["evidence"]["citations"], json!([citation()]));
    input["decisions"][0]["contrary"][0]["disposition"] = json!("rejected");
    input["decisions"][0]["review"] =
        json!({"action":"no_change","reason":"Refactor only.","citations":[citation()]});
    let after = send(&input, 0);
    let reviewed = &after["proposals"][0];
    assert_eq!(reviewed["action"], "no_change");
    assert_eq!(reviewed["state"], "for_review");
    assert_eq!(reviewed["evidence"]["action"], "amend");
    assert_eq!(after, send(&input, 0));
    for (field, bad) in [
        ("citations", json!([])),
        (
            "citations",
            json!([{"kind":"test","path":"../secret","label":"bad","lines":[2,1]}]),
        ),
        (
            "review",
            json!({"action":"amend","reason":"","citations":[citation()]}),
        ),
    ] {
        let mut invalid = input.clone();
        invalid["decisions"][0][field] = bad;
        send(&invalid, 2);
    }
    input["code_ref"] = json!("a".repeat(40));
    assert_eq!(send(&input, 6)["code"], "STALE_PROPOSAL");
    input["code_ref"] = Value::Null;
    input["paths"] = json!(["src/other.rs"]);
    send(&input, 6);
    assert_eq!(fs::read(cwd.join("knowledge/retry.md")).unwrap(), original);
}

#[test]
fn first_draft_unknown_revision_and_stale_review() {
    let root = project();
    let cwd = root.path();
    let code = "a".repeat(40);
    let bare = ok(
        cwd,
        &["propose", "--path", "src/send.rs", "--code-ref", &code],
    );
    assert_eq!(bare["code_ref"], code);
    assert_eq!(bare["affected"], json!([]));
    assert!(!bare["open_questions"].as_array().unwrap().is_empty());
    let args = &[
        "propose",
        "--path",
        "src/send.rs",
        "--code-ref",
        &code,
        "--evidence",
        "case.json",
    ];
    let decisions = json!([{"id":"local:retry","action":"create","claim":"Keep one event ID.","citations":[citation()]}]);
    write(
        cwd,
        "case.json",
        &evidence(&bare, decisions.clone()).to_string(),
    );
    let draft = ok(cwd, args);
    assert_eq!(draft["proposals"][0]["action"], "create");
    assert_eq!(fs::read_dir(cwd.join("knowledge")).unwrap().count(), 0);
    rule(
        cwd,
        "retry",
        "x-openctx-paths: [src/**]\n",
        "Keep one event ID.",
    );
    assert_eq!(response(cwd, args, 6)["code"], "STALE_PROPOSAL");
    let changed = ok(
        cwd,
        &["propose", "--path", "src/send.rs", "--code-ref", &code],
    );
    write(cwd, "case.json", &evidence(&changed, decisions).to_string());
    response(cwd, args, 2);
    assert_eq!(fs::read_dir(cwd.join("knowledge")).unwrap().count(), 1);
    response(
        cwd,
        &["propose", "--path", "src/send.rs", "--code-ref", "HEAD"],
        2,
    );
    response(
        cwd,
        &[
            "propose",
            "--path",
            "src/send.rs",
            "--expect-snapshot",
            &"0".repeat(64),
        ],
        6,
    );
}

#[test]
fn a_replacement_stays_separate_until_review() {
    let root = project();
    let cwd = root.path();
    rule(
        cwd,
        "retry",
        "x-openctx-paths: [src/**]\nx-vendor: retained\n",
        "Original.",
    );
    rule(cwd, "new", "status: draft\n", "Candidate.");
    rule(
        cwd,
        "later",
        "x-openctx-requires: [/retry.md]\n",
        "Dependent.",
    );
    let scope = ok(cwd, &["propose", "--path", "src/send.rs"]);
    assert_eq!(scope["affected"], json!(["local:later", "local:retry"]));
    let input = evidence(
        &scope,
        json!([{"id":"local:retry","action":"retire","replacement":"local:new","claim":"Use the new rule.","citations":[citation()]}]),
    );
    write(cwd, "case.json", &input.to_string());
    let out = ok(
        cwd,
        &[
            "propose",
            "--path",
            "src/send.rs",
            "--evidence",
            "case.json",
        ],
    );
    assert_eq!(out["proposals"][1]["action"], "retire");
    assert_eq!(
        ids(&ok(cwd, &["pack", "--require", "local:retry"])),
        ["local:retry"]
    );
    assert_eq!(
        ok(cwd, &["get", "local:retry"])["metadata"]["x-vendor"],
        "retained"
    );
    assert_eq!(
        ok(cwd, &["get", "local:new", "--allow-drafts"])["metadata"]["trust"],
        "unverified"
    );
}

use super::git::{commit, git};
fn has_git() -> bool {
    std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_ok()
}

fn finding<'a>(v: &'a Value, id: &str) -> &'a Value {
    v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["id"] == id)
        .unwrap()
}

fn review(cwd: &Path, id: &str, repo: &str, hash: &str, extra: &str) {
    rule(
        cwd,
        id,
        &format!(
            "x-openctx-owner: payments\nsources: [{{resource: 'urn:test:delivery'}}]\nx-openctx-reviewed-code:\n  repository: {repo}\n  commit: '{hash}'\n{extra}"
        ),
        "Reviewed.",
    );
}

#[test]
fn drift_separates_diffs_protects_dependencies_and_clears_after_review() {
    if !has_git() {
        return;
    }
    let root = project();
    let cwd = root.path();
    git(cwd, &["init", "-q"]);
    write(cwd, "src/old/send.rs", "one");
    write(cwd, "src/obsolete.rs", "remove");
    write(cwd, "src/refund.rs", "old");
    commit(cwd, "reviewed");
    let anchor = git(cwd, &["rev-parse", "HEAD"]);
    write(cwd, "src/refund.rs", "new");
    commit(cwd, "earlier change");
    let base = git(cwd, &["rev-parse", "HEAD"]);
    fs::create_dir(cwd.join("src/new")).unwrap();
    fs::rename(cwd.join("src/old/send.rs"), cwd.join("src/new/send.rs")).unwrap();
    fs::remove_file(cwd.join("src/obsolete.rs")).unwrap();
    commit(cwd, "move and remove");
    let head = git(cwd, &["rev-parse", "HEAD"]);
    write(
        cwd,
        "openctx.toml",
        "schema=1\n[[bundles]]\nalias='local'\nroot='knowledge'\n[[policies]]\nid='delivery'\npaths=['src/**']\nrequire=['local:retry']\n",
    );
    let fields = "x-openctx-paths: [src/old/**, src/new/**]\nx-openctx-requires: [/identity.md]\n";
    review(cwd, "retry", "workspace", &anchor, fields);
    review(cwd, "identity", "workspace", &anchor, "");
    review(
        cwd,
        "inbound",
        "workspace",
        &anchor,
        "x-openctx-requires: [/retry.md]\n",
    );
    rule(cwd, "unrelated", "", "Unknown.");
    let args = &["drift", "--as-of", CLOCK, "--base", &base];
    let report = ok(cwd, args);
    assert_eq!(
        report["paths"],
        json!(["src/new/send.rs", "src/obsolete.rs", "src/old/send.rs"])
    );
    assert_eq!(report["code_ref"], head);
    assert_eq!(
        report["gate"]["blocking"],
        json!(["local:identity", "local:retry"])
    );
    let hit = finding(&report, "local:retry");
    assert_eq!(hit["state"], "review_needed");
    assert_eq!(hit["lost_patterns"], json!(["src/old/**"]));
    assert_eq!(
        hit["deleted"],
        json!(["src/obsolete.rs", "src/old/send.rs"])
    );
    assert_eq!(
        hit["since_review"],
        json!([
            "src/new/send.rs",
            "src/obsolete.rs",
            "src/old/send.rs",
            "src/refund.rs"
        ])
    );
    assert_eq!(
        finding(&report, "local:inbound")["references"],
        json!(["local:retry"])
    );
    assert_eq!(finding(&report, "local:unrelated")["state"], "unknown");
    let err = response(cwd, &["drift", "--base", &base, "--gate"], 5);
    assert_eq!(err["code"], "DRIFT_FAILED");
    assert_eq!(err["details"]["schema"], "drift.v1");
    assert_eq!(report, ok(cwd, args));
    let proposal = ok(cwd, &["propose", "--base", &base, "--head", "HEAD"]);
    assert_eq!(proposal["code_ref"], head);
    assert_eq!(proposal["paths"], report["paths"]);
    review(cwd, "retry", "workspace", &head, fields);
    review(cwd, "identity", "workspace", &head, "");
    let clean = ok(cwd, &["drift", "--base", &base, "--gate"]);
    assert_eq!(finding(&clean, "local:retry")["state"], "clean");
    assert_eq!(clean["gate"]["passed"], true);
    fs::remove_file(cwd.join("knowledge/identity.md")).unwrap();
    let blocked = response(cwd, &["drift", "--base", &base, "--gate"], 5);
    assert_eq!(
        finding(&blocked["details"], "local:retry")["state"],
        "invalid"
    );
    response(cwd, &["drift", "--base", "missing"], 3);
}

#[test]
fn drift_distinguishes_unrelated_diverged_and_unavailable_history() {
    if !has_git() {
        return;
    }
    let root = project();
    let cwd = root.path();
    git(cwd, &["init", "-q", "-b", "primary"]);
    write(cwd, "src/send.rs", "one");
    commit(cwd, "base");
    let anchor = git(cwd, &["rev-parse", "HEAD"]);
    git(cwd, &["checkout", "-qb", "side"]);
    write(cwd, "src/send.rs", "two");
    commit(cwd, "side");
    let other = git(cwd, &["rev-parse", "HEAD"]);
    git(cwd, &["checkout", "-q", "primary"]);
    write(cwd, "outside.txt", "three");
    commit(cwd, "unrelated");
    let paths = "x-openctx-paths: [src/**]\n";
    review(cwd, "delivery", "workspace", &anchor, paths);
    review(cwd, "diverged", "workspace", &other, paths);
    review(cwd, "bad", "workspace", "HEAD", paths);
    review(cwd, "missing", "workspace", &"c".repeat(40), paths);
    review(
        cwd,
        "expired",
        "workspace",
        &anchor,
        "stale_after: '2021-01-01'\n",
    );
    rule(cwd, "broken", "", "[missing](other.md)");
    rule(
        cwd,
        "no-evidence",
        &format!("x-openctx-reviewed-code: {{repository: workspace, commit: '{anchor}'}}\n"),
        "Undocumented",
    );
    let args = &["drift", "--base", "HEAD~1", "--as-of", CLOCK, "--gate"];
    let result = ok(cwd, args);
    assert_eq!(finding(&result, "local:delivery")["state"], "clean");
    for id in ["local:diverged", "local:missing", "local:no-evidence"] {
        assert_eq!(finding(&result, id)["state"], "unknown");
    }
    assert_eq!(finding(&result, "local:bad")["state"], "invalid");
    assert_eq!(finding(&result, "local:broken")["state"], "invalid");
    assert_eq!(finding(&result, "local:expired")["state"], "review_needed");
    commit(cwd, "knowledge");
    let tmp = tempdir().unwrap();
    git(
        tmp.path(),
        &[
            "clone",
            "-q",
            "--no-local",
            "--depth",
            "1",
            cwd.to_str().unwrap(),
            "shallow",
        ],
    );
    let shallow = ok(&tmp.path().join("shallow"), &["drift", "--base", "HEAD"]);
    assert_eq!(finding(&shallow, "local:delivery")["state"], "unknown");
}

#[test]
fn separate_checkouts_resolve_only_explicit_review_identities() {
    if !has_git() {
        return;
    }
    let root = project();
    let cwd = root.path();
    let ext = tempdir().unwrap();
    let remote = ext.path();
    for dir in [cwd, remote] {
        git(dir, &["init", "-q"]);
        write(dir, "src/change", "old");
        commit(dir, "first");
    }
    let anchor = git(remote, &["rev-parse", "HEAD"]);
    write(remote, "src/change", "new");
    commit(remote, "changed");
    review(
        cwd,
        "remote",
        "payments",
        &anchor,
        "x-openctx-paths: [src/**]\n",
    );
    let unknown = ok(cwd, &["drift", "--base", "HEAD"]);
    assert_eq!(finding(&unknown, "local:remote")["state"], "unknown");
    let map = format!("payments={}", remote.display());
    let report = ok(cwd, &["drift", "--base", "HEAD", "--repo", &map]);
    let row = finding(&report, "local:remote");
    assert_eq!(row["since_review"], json!(["src/change"]));
    assert_eq!(row["changed_paths"], json!([]));
    assert_eq!(row["state"], "review_needed");
    response(
        cwd,
        &["drift", "--base", "HEAD", "--repo", &map, "--repo", &map],
        2,
    );
}

#[test]
fn deleted_policy_target_and_missing_root_still_gate_in_a_nested_workspace() {
    if !has_git() {
        return;
    }
    let repo = tempdir().unwrap();
    let cwd = repo.path().join("nested");
    fs::create_dir(&cwd).unwrap();
    ok(&cwd, &["init", "--root", "knowledge"]);
    git(repo.path(), &["init", "-q"]);
    write(&cwd, "src/old file.rs", "one");
    write(repo.path(), "src/unrelated.rs", "other");
    commit(repo.path(), "before");
    let anchor = git(repo.path(), &["rev-parse", "HEAD"]);
    fs::remove_file(cwd.join("src/old file.rs")).unwrap();
    commit(repo.path(), "remove");
    write(
        &cwd,
        ".openctx/config.toml",
        "schema=1\n[[bundles]]\nalias='local'\nroot='knowledge'\n[[policies]]\nid='delivery'\npaths=['src/**']\nrequire=['local:missing','local:retry']\n",
    );
    review(&cwd, "retry", "workspace", &anchor, "");
    let err = response(&cwd, &["drift", "--base", "HEAD~1", "--gate"], 5);
    let details = &err["details"];
    let missing = finding(details, "local:missing");
    assert_eq!(missing["state"], "invalid");
    assert_eq!(missing["changed_paths"], json!(["src/old file.rs"]));
    assert_eq!(
        finding(details, "local:retry")["lost_patterns"],
        json!(["src/**"])
    );
}
