use super::*;

fn isolated(cwd: &Path, args: &[&str], exit: i32) -> Value {
    let dir = tempdir().unwrap();
    let cache = dir.path().join("cache");
    let result = run(cwd, args)
        .args(["--format", "json"])
        .env("XDG_CACHE_HOME", &cache)
        .env_remove("OPENCTX_ORT_DYLIB")
        .assert()
        .code(exit);
    let output = result.get_output();
    let bytes = if exit == 0 {
        &output.stdout
    } else {
        delivered_nothing(output);
        &output.stderr
    };
    if !args.contains(&"build") {
        assert!(!cache.exists());
    }
    serde_json::from_slice(bytes).unwrap()
}

fn delivered_nothing(output: &std::process::Output) {
    assert!(output.stdout.is_empty());
    assert!(!String::from_utf8_lossy(&output.stderr).contains("private task"));
}

#[test]
fn explicit_semantic_requires_local_assets_and_keeps_default_lookups_offline() {
    let cwd = delivery();
    assert_eq!(ok(&cwd, &["search", "retry"])["schema"], "search.v1");
    assert_eq!(
        ok(&cwd, &["pack", "--task", "retry"])["schema"],
        "packet.v1"
    );
    assert_eq!(
        response(&cwd, &["index", "build", "--model-dir", "relative"], 2)["code"],
        "USAGE"
    );
    let empty = tempdir().unwrap();
    let failed = isolated(
        &cwd,
        &[
            "index",
            "build",
            "--model-dir",
            empty.path().to_str().unwrap(),
        ],
        2,
    );
    assert_eq!(failed["code"], "SEMANTIC_UNAVAILABLE");
    for args in [
        vec!["search", "private task", "--retrieval", "semantic"],
        vec!["pack", "--task", "private task", "--retrieval", "semantic"],
    ] {
        let v = isolated(&cwd, &args, 2);
        assert_eq!(v["code"], "SEMANTIC_UNAVAILABLE");
        if !cfg!(feature = "semantic") {
            assert!(
                v["message"]
                    .as_str()
                    .unwrap()
                    .contains("--features semantic")
            );
        } else if cfg!(all(
            target_os = "linux",
            target_arch = "x86_64",
            target_env = "gnu"
        )) {
            assert_eq!(v["details"]["reason"], "index_missing");
        }
    }
    for args in [
        vec!["search", "local:rules/retry", "--retrieval", "semantic"],
        vec![
            "pack",
            "--path",
            "src/delivery/a.rs",
            "--retrieval",
            "semantic",
        ],
        vec![
            "pack",
            "--require",
            "local:rules/retry",
            "--retrieval",
            "semantic",
        ],
    ] {
        let v = isolated(&cwd, &args, 0);
        assert_eq!(v["retrieval"], json!({"mode":"semantic","route":"lexical"}));
        assert!(v["schema"].as_str().unwrap().ends_with(".v2"));
    }
}

#[test]
fn request_versions_are_closed_before_applying_overrides() {
    let cwd = delivery();
    let api = openctx::Workspace::open(&cwd).unwrap();
    for invalid in [
        json!({"schema":"request.v1","task":"retry","retrieval":"semantic"}),
        json!({"schema":"request.v2","task":"retry","retrieval":null}),
        json!({"schema":"request.v2","task":"retry","retrieval":"fusion"}),
        json!({"schema":"request.v2","task":"retry"}),
    ] {
        assert_eq!(api.pack(&invalid.to_string()).unwrap_err().code, "USAGE");
        run(
            &cwd,
            &[
                "pack",
                "--request",
                "-",
                "--retrieval",
                "lexical",
                "--format",
                "json",
            ],
        )
        .write_stdin(invalid.to_string())
        .assert()
        .code(2)
        .stdout("");
    }
    let input = json!({"schema":"request.v2","task":"retry","retrieval":"semantic","format":"json","as_of":CLOCK});
    let packet: Value = serde_json::from_str(&api.pack(&input.to_string()).unwrap()).unwrap();
    assert_eq!(packet["schema"], "packet.v2");
    let cli = run(&cwd, &["pack", "--request", "-", "--retrieval", "lexical"])
        .write_stdin(input.to_string())
        .assert()
        .success();
    let value: Value = serde_json::from_slice(&cli.get_output().stdout).unwrap();
    assert_eq!(value["retrieval"]["mode"], "lexical");
    assert_eq!(value["items"], packet["items"]);
}

#[test]
fn snapshot_trust_scope_and_budget_errors_come_first() {
    let dir = project();
    let cwd = dir.path();
    write(
        cwd,
        "openctx.toml",
        include_str!("../../fixtures/policy/openctx.toml"),
    );
    rule(cwd, "rules/retry", "", "Unverified");
    let task = ["pack", "--retrieval", "semantic", "--task", "private task"];
    for (flags, code, exit) in [
        (
            vec!["--path", "src/delivery/x.rs", "--min-trust", "unverified"],
            "REQUIRED_UNAVAILABLE",
            4,
        ),
        (
            vec!["--require", "local:missing"],
            "REQUIRED_UNAVAILABLE",
            4,
        ),
        (
            vec!["--require", "local:rules/retry", "--max-bytes", "512"],
            "BUDGET_TOO_SMALL",
            4,
        ),
        (
            vec!["--expect-snapshot", &"a".repeat(64)],
            "SNAPSHOT_MISMATCH",
            6,
        ),
    ] {
        let args = [&task[..], &flags].concat();
        assert_eq!(isolated(cwd, &args, exit)["code"], code);
    }
}

#[test]
fn fallback_degrades_only_when_needed_and_preserves_require_match() {
    let dir = project();
    let cwd = dir.path();
    rule(cwd, "base", "", "Always preserve this key.");
    let reason = if !cfg!(feature = "semantic") {
        "feature_disabled"
    } else if cfg!(all(
        target_os = "linux",
        target_arch = "x86_64",
        target_env = "gnu"
    )) {
        "index_missing"
    } else {
        "unsupported_platform"
    };
    let expected = json!({"mode":"fallback","route":"lexical","degraded_reason":reason});
    for mut args in [
        vec!["search", "нетсовпадений"],
        vec!["pack", "--task", "нетсовпадений"],
    ] {
        args.extend(["--retrieval", "fallback"]);
        let empty = isolated(cwd, &args, 0);
        assert_eq!(empty["outcome"], "empty");
        assert_eq!(empty["retrieval"], expected);
        args.push("--require-match");
        let failure = isolated(cwd, &args, 4);
        assert_eq!(failure["code"], "NO_MATCH");
        assert_eq!(failure["details"]["retrieval"], expected);
    }
    let mandatory = isolated(
        cwd,
        &[
            "pack",
            "--require",
            "local:base",
            "--task",
            "unknown",
            "--require-match",
            "--retrieval",
            "fallback",
        ],
        0,
    );
    assert_eq!(mandatory["retrieval"], expected);
    assert_eq!(ids(&mandatory), ["local:base"]);
    let found = isolated(
        cwd,
        &["pack", "--task", "preserve key", "--retrieval", "fallback"],
        0,
    );
    assert_eq!(
        found["retrieval"],
        json!({"mode":"fallback","route":"lexical"})
    );
}

#[test]
fn fallback_budgets_the_actual_degraded_packet_including_the_final_lf() {
    let cwd = delivery();
    let mut args = vec![
        "pack",
        "--task",
        "nothingzzzx",
        "--require",
        "local:rules/retry",
        "--retrieval",
        "fallback",
        "--as-of",
        CLOCK,
        "--max-bytes",
        "999",
    ];
    let packet = isolated(&cwd, &args, 0);
    assert_eq!(packet["retrieval"]["route"], "lexical");
    assert!(packet["retrieval"]["degraded_reason"].is_string());
    let bytes = serde_json::to_vec(&packet).unwrap().len() + 1;
    assert!((512..1000).contains(&bytes));
    let limit = bytes.to_string();
    *args.last_mut().unwrap() = &limit;
    let exact = isolated(&cwd, &args, 0);
    assert_eq!(serde_json::to_vec(&exact).unwrap().len() + 1, bytes);
    assert_eq!(ids(&exact), ["local:rules/retry"]);
    assert_eq!(exact["items"][0]["excerpt"], false);
    let smaller = (bytes - 1).to_string();
    *args.last_mut().unwrap() = &smaller;
    assert_eq!(isolated(&cwd, &args, 4)["code"], "BUDGET_TOO_SMALL");
}
