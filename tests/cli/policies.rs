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
