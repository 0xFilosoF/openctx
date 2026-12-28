use {
    assert_cmd::{Command, cargo::cargo_bin},
    serde_json::{Value, json},
    std::{collections::BTreeMap, fs, path::Path},
};

fn validators() -> BTreeMap<String, jsonschema::Validator> {
    let mut schemas = BTreeMap::new();
    for file in ["schemas/v1", "schemas/v2"]
        .into_iter()
        .flat_map(|dir| fs::read_dir(dir).unwrap())
    {
        let path = file.unwrap().path();
        let schema: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let validator = jsonschema::validator_for(&schema).unwrap();
        schemas.insert(
            path.file_stem().unwrap().to_str().unwrap().to_owned(),
            validator,
        );
    }
    assert_eq!(schemas.len(), 36);
    schemas
}

#[test]
fn all_published_objects_are_valid() {
    let schemas = validators();
    let check = |value: &Value| {
        let name = value["schema"].as_str().unwrap();
        if let Err(e) = schemas[name].validate(value) {
            panic!("{name} error at {}: {e}", e.instance_path())
        }
    };
    let base = Path::new("examples/delivery");
    let packet: Value = serde_json::from_str(include_str!("golden/delivery.json")).unwrap();
    for name in ["handoff", "request", "packet", "result"] {
        let mut v: Value =
            serde_json::from_slice(&fs::read(base.join(format!("{name}.v1.json"))).unwrap())
                .unwrap();
        check(&v);
        match name {
            "packet" => assert_eq!(v, packet),
            "handoff" | "result" => assert_eq!(v["snapshot_id"], packet["snapshot_id"]),
            _ => {}
        }
        v["unexpected"] = json!(true);
        assert_eq!(
            schemas[&format!("{name}.v1")].is_valid(&v),
            name == "packet"
        );
    }
    for path in [
        "examples/delivery/cases.jsonl",
        "fixtures/eval/development.jsonl",
        "fixtures/eval/held-out.jsonl",
    ] {
        for line in fs::read_to_string(path).unwrap().lines() {
            check(&serde_json::from_str(line).unwrap());
        }
    }
    for args in [
        vec!["version"],
        vec!["status"],
        vec!["add", "codex", "--dry-run"],
        vec!["remove", "claude", "--dry-run"],
        vec!["pack", "--task", "retry", "--explain"],
        vec!["get", "local:rules/retry"],
        vec!["check"],
        vec!["search", "audit", "--explain"],
        vec!["search", "retry", "--retrieval", "fallback", "--explain"],
        vec![
            "search",
            "local:rules/retry",
            "--retrieval",
            "semantic",
            "--explain",
        ],
        vec![
            "pack",
            "--task",
            "retry",
            "--retrieval",
            "lexical",
            "--explain",
        ],
        vec!["impact", "--path", "src/delivery/send.rs"],
        vec!["propose", "--path", "src/delivery/send.rs"],
        vec!["eval", "--cases", "cases.jsonl", "--compare"],
        vec!["skill", "install", "--target", "claude", "--dry-run"],
    ] {
        let mut c = Command::new(cargo_bin!("openctx"));
        c.current_dir(base).args(args).args(["--format", "json"]);
        let a = c.assert().success();
        check(&serde_json::from_slice(&a.get_output().stdout).unwrap());
    }
    let dir = tempfile::tempdir().unwrap();
    let mut c = Command::new(cargo_bin!("openctx"));
    c.current_dir(dir.path()).args(["init", "--format", "json"]);
    let a = c.assert().success();
    check(&serde_json::from_slice(&a.get_output().stdout).unwrap());
    let a = Command::new(cargo_bin!("openctx"))
        .args(["--format=json", "unknown"])
        .assert()
        .code(2);
    check(&serde_json::from_slice(&a.get_output().stderr).unwrap());
    assert!(!schemas["request.v1"].is_valid(&json!({"schema":"request.v1","role":"qa"})));
    let request = json!({"schema":"request.v2","retrieval":"semantic","task":"retry"});
    check(&request);
    assert!(!schemas["request.v1"].is_valid(&request));
    assert!(!schemas["request.v2"].is_valid(&json!({"schema":"request.v2","task":"retry"})));
    for bad in [
        "local:../demo",
        "local:bad//id",
        "local:/abs",
        "local:foo/../bar",
        "local:foo\\bar",
        "local:bad\nname",
    ] {
        assert!(
            !schemas["request.v1"].is_valid(&json!({"schema":"request.v1","required":[bad]})),
            "{bad}"
        );
    }
}

#[test]
fn skill_frontmatter_and_cli_stay_aligned() {
    use saphyr_parser::{Event, Parser};
    let mut cmd = openctx::command();
    cmd.build();
    for (name, text) in [
        (
            "openctx-workflow",
            include_str!("../skills/openctx-workflow/SKILL.md"),
        ),
        (
            "openctx-author",
            include_str!("../skills/openctx-author/SKILL.md"),
        ),
    ] {
        let (meta, guide) = text
            .strip_prefix("---\n")
            .unwrap()
            .split_once("\n---\n")
            .unwrap();
        let tokens = Parser::new_from_str(meta)
            .map(|event| event.unwrap().0)
            .filter_map(|event| {
                if let Event::Scalar(v, ..) = event {
                    Some(v.into_owned())
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        assert_eq!(tokens[0..3], ["name", name, "description"]);
        assert!(!tokens[3].is_empty() && tokens[3].len() < 1024);
        for arg in guide.split_whitespace().filter(|s| s.starts_with("--")) {
            // The frontmatter fence of an example is not a flag.
            let flag = arg.trim_matches(|c: char| !c.is_alphabetic());
            if flag.is_empty() {
                continue;
            }
            assert!(
                cmd.get_subcommands()
                    .flat_map(|c| c.get_arguments())
                    .any(|a| a.get_long() == Some(flag)),
                "{flag}"
            );
        }
    }
    cmd.debug_assert();
}

#[test]
fn fallback_driver_envelopes_keep_five_arm_protocol_closed() {
    let schemas = validators();
    let mut session = json!({
        "schema":"trial-session.v2","arm":"F","retrieval":"fallback","client":{"agent":"codex","name":"stub"},
        "id":"review","task":"review changes","paths":["src/test.rs"],"code_ref":"a".repeat(40),
        "as_of":"2026-12-01T00:00:00Z","binary":"/opt/openctx",
        "controls":{"model":"stub","safety":"local","permissions":"fixed","acceptance":"synthetic","timeout_seconds":10}
    });
    assert!(schemas["trial-session.v2"].is_valid(&session));
    session["arm"] = json!("D");
    assert!(!schemas["trial-session.v2"].is_valid(&session));
    session["schema"] = json!("trial-session.v1");
    assert!(!schemas["trial-session.v1"].is_valid(&session));
    session.as_object_mut().unwrap().remove("retrieval");
    assert!(schemas["trial-session.v1"].is_valid(&session));
    let mut observation = json!({
        "schema":"trial-observation.v2","ids":["local:test"],"full":["local:test"],"applied":[],
        "accepted":true,"first_pass":true,"failure":null,"before_action":true,"calls":1,"review_minutes":2.5,
        "cost":0.2,"input_tokens":60,"output_tokens":30,"violations":0,"corrections":0,"first_useful_ms":25.0,
        "outcome":"ok","snapshot_id":"b".repeat(64),"retrieval":{"mode":"fallback","route":"semantic",
        "provider_fingerprint":"c".repeat(64),"threshold_revision":"pinned"}
    });
    assert!(schemas["trial-observation.v2"].is_valid(&observation));
    observation["retrieval"]["degraded_reason"] = json!("index_missing");
    assert!(!schemas["trial-observation.v2"].is_valid(&observation));
}
