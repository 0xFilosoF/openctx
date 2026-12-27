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
