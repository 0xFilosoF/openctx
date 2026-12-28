use super::*;

const CONFIG: &str = include_str!("../../fixtures/policy/openctx.toml");
const REVIEW: &str = "verified: [{by: 'human:team', at: '2026-11-01'}]\n";
const PACK: &[&str] = &[
    "pack",
    "--path",
    "./src\\delivery//send.rs",
    "--explain",
    "--as-of",
    CLOCK,
];

#[test]
fn reviewed_delivery_and_unchanged_legacy_lookup() {
    let dir = project();
    let cwd = dir.path();
    write(cwd, "openctx.toml", CONFIG);
    let path = "knowledge/rules/retry.md";
    write(
        cwd,
        path,
        include_str!("../../fixtures/policy/knowledge/rules/retry.md"),
    );
    assert_eq!(response(cwd, PACK, 4)["code"], "REQUIRED_UNAVAILABLE");
    response(
        cwd,
        &[
            "pack",
            "--path",
            "src/delivery/x",
            "--min-trust",
            "unverified",
        ],
        4,
    );
    let optional = ok(cwd, &["pack", "--task", "retry", "--explain"]);
    assert_eq!(optional["items"][0]["required"], false);
    assert!(optional.get("requirements").is_none());
    assert_eq!(
        ok(cwd, &["pack", "--path", "src/Delivery/send.rs"])["outcome"],
        "empty"
    );
    assert_eq!(
        ok(cwd, &["search", "retry", "--path", "src/delivery/a"])["outcome"],
        "ok"
    );
    write(cwd, path, include_str!("../../fixtures/policy/reviewed.md"));
    let v = ok(cwd, PACK);
    assert_eq!(v["items"][0]["required"], true);
    assert_eq!(v["items"][0]["excerpt"], false);
    assert_eq!(
        v["requirements"]["matches"],
        json!({"delivery":["src/delivery/send.rs"]})
    );
    assert_eq!(v["policy"]["min_trust"], "human-reviewed");
    assert_eq!(
        v["requirements"]["origins"]["local:rules/retry"],
        json!(["policy:delivery"])
    );
    assert_eq!(
        response(
            cwd,
            &["pack", "--path", "src/delivery/x", "--max-bytes", "512"],
            4
        )["code"],
        "BUDGET_TOO_SMALL"
    );
    write(
        cwd,
        "openctx.toml",
        &CONFIG.replace("id = \"delivery\"", "id = \"shipping\""),
    );
    response(
        cwd,
        &[
            "pack",
            "--path",
            "src/delivery/x",
            "--expect-snapshot",
            v["snapshot_id"].as_str().unwrap(),
        ],
        6,
    );
}

#[test]
fn strictest_floor_covers_optional_redirects_and_dependencies() {
    let dir = project();
    let cwd = dir.path();
    write(
        cwd,
        "openctx.toml",
        &format!(
            "{CONFIG}\n[[policies]]\nid='all'\npaths=['src/**']\nrequire=['local:rules/retry','local:b']\nmin_trust='machine-confirmed'\n"
        ),
    );
    rule(
        cwd,
        "rules/retry",
        "status: deprecated\nsuperseded_by: /a.md\n",
        "retired",
    );
    rule(
        cwd,
        "a",
        &format!("{REVIEW}x-openctx-requires: [/dep.md]\n"),
        "new",
    );
    rule(cwd, "b", REVIEW, "also");
    rule(cwd, "untrusted", "x-openctx-paths: [src/**]\n", "untrusted");
    rule(cwd, "dep", "", "blocked");
    response(cwd, PACK, 4);
    rule(
        cwd,
        "dep",
        &format!("{REVIEW}stale_after: '2026-10-01'\n"),
        "expired",
    );
    response(cwd, PACK, 4);
    rule(
        cwd,
        "dep",
        &format!("{REVIEW}x-openctx-requires: [/a.md]\n"),
        "cycle",
    );
    response(cwd, PACK, 4);
    rule(cwd, "dep", REVIEW, "approved");
    let mut args = PACK.to_vec();
    args.extend(["--require", "local:rules/retry"]);
    let p = ok(cwd, &args);
    assert_eq!(ids(&p), ["local:a", "local:dep", "local:b"]);
    let origins = &p["requirements"]["origins"];
    assert_eq!(
        origins["local:rules/retry"],
        json!(["explicit", "policy:all", "policy:delivery"])
    );
    assert_eq!(origins["local:a"], json!(["redirect:local:rules/retry"]));
    assert_eq!(origins["local:dep"], json!(["requires:local:a"]));
    assert!(
        p["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["required"] == true && i["excerpt"] == false)
    );
    args.extend(["--max-items", "2"]);
    response(cwd, &args, 4);
    rule(
        cwd,
        "b",
        "verified: [{by: build, at: '2026-11-01'}]\n",
        "machine",
    );
    response(
        cwd,
        &["pack", "--path", "src/a", "--min-trust", "human-reviewed"],
        4,
    );
    assert_eq!(
        ok(cwd, &["pack", "--path", "src/a"])["policy"]["min_trust"],
        "machine-confirmed"
    );
}

#[test]
fn configuration_validates_all_globs_and_required_ids() {
    let dir = project();
    let cwd = dir.path();
    for bad in [
        CONFIG.replace("src/delivery/**", "../outside"),
        CONFIG.replace("src/delivery/**", "[a"),
        CONFIG.replace("local:rules/retry", "rules/retry"),
        format!("{CONFIG}\n[[policies]]\nid='delivery'\npaths=['src/**']\nrequire=['local:r']\n"),
    ] {
        write(cwd, "openctx.toml", &bad);
        assert_eq!(response(cwd, &["check"], 2)["code"], "BAD_CONFIG");
    }
    write(cwd, "openctx.toml", CONFIG);
    response(cwd, PACK, 4);
    write(
        cwd,
        "openctx.toml",
        &format!("{CONFIG}\n[[bundles]]\nalias='other'\nroot='missing'\n"),
    );
    response(
        cwd,
        &["pack", "--path", "src/delivery/send.rs", "--only", "other"],
        4,
    );
}

#[test]
fn readiness_resolves_all_policy_roots_and_rejects_empty_rule_bodies() {
    let dir = project();
    let cwd = dir.path();
    write(cwd, "openctx.toml", CONFIG);
    rule(cwd, "other", REVIEW, "A valid but unrelated rule.");
    let strict = response(cwd, &["check", "--strict"], 5);
    assert_eq!(
        strict["details"]["findings"][0]["code"],
        "POLICY_UNAVAILABLE"
    );
    assert!(
        strict["details"]["findings"][0]["message"]
            .as_str()
            .unwrap()
            .contains("local:rules/retry")
    );
    assert_eq!(ok(cwd, &["status"])["state"], "degraded");
    response(cwd, &["add", "codex"], 5);
    assert!(!cwd.join(".codex").exists());

    rule(cwd, "rules/retry", REVIEW, "  ");
    response(cwd, &["pack", "--require", "local:rules/retry"], 4);
    response(cwd, PACK, 4);
    assert_eq!(
        ok(cwd, &["get", "local:rules/retry"])["id"],
        "local:rules/retry"
    );
    rule(
        cwd,
        "rules/retry",
        &format!("{REVIEW}x-openctx-requires: [/dep.md]\n"),
        "Retry.",
    );
    rule(cwd, "dep", REVIEW, "");
    response(cwd, PACK, 4);
    rule(cwd, "dep", "", "Trust required.");
    response(cwd, &["check", "--strict"], 5);
    rule(cwd, "dep", REVIEW, "Ready.");
    ok(cwd, &["check", "--strict"]);
    assert_eq!(ok(cwd, &["status"])["state"], "verified");
}

#[test]
fn trust_is_evaluated_per_query_on_one_snapshot() {
    let dir = project();
    rule(
        dir.path(),
        "topic",
        "verified: [{by: 'human:t', at: '2026-12-20'}, {by: 'ci', at: '2026-11-07'}, {by: 'human:t', at: '2026-12-02T03:00:00+03:00'}]\n",
        "Check topic.",
    );
    let ws = openctx::Workspace::open(dir.path()).unwrap();
    let query = |at, floor| {
        ws.pack(&json!({"schema":"request.v1","as_of":at,"required":["local:topic"],"min_trust":floor,"format":"json"}).to_string())
    };
    let boundary = query("2026-12-02T00:00:00Z", "human-reviewed").unwrap();
    assert!(boundary.contains("\"trust\":\"human-reviewed\""));
    assert_eq!(query(CLOCK, "human-reviewed").unwrap_err().exit, 4);
    assert!(
        query(CLOCK, "machine-confirmed")
            .unwrap()
            .contains("\"trust\":\"machine-confirmed\"")
    );
    assert_eq!(
        ok(dir.path(), &["get", "local:topic", "--as-of", CLOCK])["metadata"]["trust"],
        "machine-confirmed"
    );
    assert_eq!(
        ok(
            dir.path(),
            &["search", "topic", "--as-of", "2026-10-01T00:00:00Z"]
        )["matches"][0]["trust"],
        "unverified"
    );
}

#[test]
fn expected_policy_requires_a_real_path_match_even_with_the_right_text() {
    let dir = project();
    let cwd = dir.path();
    write(cwd, "openctx.toml", CONFIG);
    rule(cwd, "rules/retry", REVIEW, "retry");
    let mut args = PACK.to_vec();
    let original = ok(cwd, &args);
    args.extend(["--expect-policy", "delivery"]);
    assert_eq!(ok(cwd, &args), original);
    let mut wrong = vec![
        "pack",
        "--task",
        "retry",
        "--require-match",
        "--path",
        "src/moved.rs",
    ];
    assert_eq!(ids(&ok(cwd, &wrong)), ["local:rules/retry"]);
    wrong.extend([
        "--expect-policy",
        "delivery",
        "--allow-partial",
        "--require",
        "local:rules/retry",
    ]);
    let err = response(cwd, &wrong, 4);
    assert_eq!(err["code"], "REQUIRED_UNAVAILABLE");
    assert_eq!(err["details"]["unmatched_policy"], "delivery");
    args.extend(["--expect-policy", "audit"]);
    response(cwd, &args, 4);
    args.pop();
    args.push("Bad!");
    response(cwd, &args, 2);
    write(
        cwd,
        "openctx.toml",
        &CONFIG.replace("id = \"delivery\"", "id = \"renamed\""),
    );
    response(cwd, &args[..args.len() - 2], 4);
}

#[test]
fn expected_policies_cover_multiple_paths_including_request_files() {
    let dir = project();
    let cwd = dir.path();
    write(
        cwd,
        "openctx.toml",
        &format!(
            "{CONFIG}\n[[policies]]\nid='audit'\npaths=['logs/**']\nrequire=['local:rules/retry']\n"
        ),
    );
    rule(cwd, "rules/retry", REVIEW, "retry");
    write(
        cwd,
        "request.json",
        r#"{"schema":"request.v1","paths":["src/delivery/a","logs/x"]}"#,
    );
    let mut args = vec![
        "pack",
        "--request",
        "request.json",
        "--explain",
        "--expect-policy",
        "audit",
        "--expect-policy",
        "delivery",
    ];
    let result = ok(cwd, &args);
    assert_eq!(
        result["requirements"]["matches"],
        json!({"audit":["logs/x"],"delivery":["src/delivery/a"]})
    );
    args.extend(["--path", "src/delivery/a"]);
    response(cwd, &args, 4);
    response(
        cwd,
        &[
            "pack",
            "--bundle",
            "knowledge",
            "--path",
            "src/delivery/a",
            "--expect-policy",
            "delivery",
        ],
        4,
    );
}
