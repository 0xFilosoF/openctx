use {
    assert_cmd::{Command, cargo::cargo_bin},
    serde_json::{Value, json},
    std::{
        fs,
        path::{Path, PathBuf},
    },
    tempfile::{TempDir, tempdir},
};

const CLOCK: &str = "2026-12-01T00:00:00Z";
fn binary() -> &'static Path {
    cargo_bin!("openctx")
}
fn delivery() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/delivery")
}
fn run(cwd: &Path, args: &[&str]) -> Command {
    let mut c = Command::new(binary());
    c.current_dir(cwd).args(args);
    c
}
fn response(cwd: &Path, args: &[&str], exit: i32) -> Value {
    let mut c = run(cwd, args);
    c.args(["--format", "json"]);
    let a = c.assert().code(exit);
    let output = a.get_output();
    let data = if exit == 0 {
        assert!(
            output.stderr.is_empty(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        &output.stdout
    } else {
        assert!(output.stdout.is_empty());
        &output.stderr
    };
    let v: Value = serde_json::from_slice(data).unwrap();
    assert_eq!(
        &format!("{v}\n").as_bytes(),
        &data.as_slice(),
        "non-canonical JSON"
    );
    if exit != 0 {
        assert_eq!(v["exit"], exit);
        assert_eq!(v["schema"], "error.v1");
    }
    v
}
fn ok(cwd: &Path, args: &[&str]) -> Value {
    response(cwd, args, 0)
}
fn write(root: &Path, path: &str, data: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, data).unwrap();
}
fn project() -> TempDir {
    let dir = tempdir().unwrap();
    // Keep the 0.2 layout under continuous compatibility coverage.
    write(
        dir.path(),
        "openctx.toml",
        "schema=1\n[[bundles]]\nalias='local'\nroot='knowledge'\n",
    );
    fs::create_dir(dir.path().join("knowledge")).unwrap();
    dir
}
fn rule(cwd: &Path, id: &str, fields: &str, text: &str) {
    write(
        cwd,
        &if cwd.join(".openctx/knowledge").is_dir() {
            format!(".openctx/knowledge/{id}.md")
        } else {
            format!("knowledge/{id}.md")
        },
        &format!("---\ntype: Rule\n{fields}---\n{text}\n"),
    );
}
fn ids(packet: &Value) -> Vec<&str> {
    packet["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["id"].as_str().unwrap())
        .collect()
}
#[path = "cli/git.rs"]
mod git;
#[path = "cli/mcp.rs"]
mod mcp;
#[path = "cli/operations.rs"]
mod operations;
#[path = "cli/policies.rs"]
mod policies;
#[path = "cli/reader.rs"]
mod reader;
#[path = "cli/retrieval.rs"]
mod retrieval;
#[path = "cli/review.rs"]
mod review;
#[path = "cli/semantic.rs"]
mod semantic;
#[path = "cli/setup.rs"]
mod setup;
#[path = "cli/wiki.rs"]
mod wiki;

#[test]
fn golden_and_request_override() {
    let root = delivery();
    let golden = include_str!("golden/delivery.json");
    for args in [
        vec!["pack", "--request", "request.v1.json"],
        vec![
            "pack",
            "--task",
            "retry",
            "--role",
            "backend",
            "--path",
            "src/delivery/send.rs",
            "--as-of",
            CLOCK,
            "--format",
            "json",
            "--explain",
        ],
        vec![
            "pack",
            "--bundle",
            ".openctx/knowledge",
            "--request",
            "request.v1.json",
            "--path",
            "src\\delivery\\send.rs",
        ],
    ] {
        run(&root, &args)
            .env("PATH", "")
            .assert()
            .success()
            .stdout(golden)
            .stderr("");
    }
    let packet = ok(
        &root,
        &[
            "pack",
            "--request",
            "request.v1.json",
            "--task",
            "audit",
            "--path",
            "src/audit/event.rs",
        ],
    );
    assert_eq!(ids(&packet), ["local:rules/audit"]);
    let a = ok(
        &root,
        &[
            "pack",
            "--path",
            "src/delivery/send.rs",
            "--role",
            "backend",
            "--explain",
        ],
    );
    assert_eq!(
        a["items"][0]["explain"]["patterns"],
        json!(["src/delivery/**"])
    );
    assert_eq!(a["items"][0]["score_micros"], 2500000);
    assert_eq!(a["items"][0]["lines"], json!([7, 7]));
    let request = include_str!("../examples/delivery/request.v1.json");
    run(&root, &["pack", "--request", "-"])
        .write_stdin(request)
        .assert()
        .success()
        .stdout(golden);
}
#[test]
fn usage_and_stdin() {
    let dir = delivery();
    for args in [
        vec!["pack", "--role", "reviewer"],
        vec!["pack", "--task", "   "],
        vec!["pack", "--path", "../secret"],
        vec!["pack", "--task", "retry", "--role", "Bad Role"],
        vec!["pack", "--task", "retry", "--max-bytes", "511"],
        vec!["pack", "--task", "retry", "--budget", "512"],
        vec!["pack", "--task", "retry", "--max-items", "65"],
        vec!["pack", "--task", "retry", "--link-depth", "2"],
        vec![
            "pack",
            "--task",
            "r",
            "--max-bytes",
            "8192",
            "--budget",
            "512",
            "--tokenizer",
            "cl100k_base",
        ],
        vec!["pack", "--task-file", "-", "--request", "-"],
        vec!["search", "retry", "--typo"],
        vec!["get", "local:../rules"],
        vec!["get", "local:rules//retry"],
        vec!["get", "/abs"],
        vec!["get", "local:bad\\id"],
        vec!["check", "--head", "HEAD"],
        vec!["skill", "print"],
        vec!["impact"],
        vec!["unknown"],
    ] {
        assert_eq!(response(&dir, &args, 2)["code"], "USAGE", "{args:?}");
    }
    for raw in [
        r#"{"task":"retry"}"#,
        r#"{"schema":"request.v2","task":"retry"}"#,
        r#"{"schema":"request.v1","task":"retry","root":"/"}"#,
        r#"{"schema":"request.v1","role":null,"task":"retry"}"#,
        r#"{"schema":"request.v1","task":"retry","task":"audit"}"#,
    ] {
        run(&dir, &["pack", "--request", "-", "--format=json"])
            .write_stdin(raw)
            .assert()
            .code(2)
            .stdout("");
    }
    run(&dir, &["pack", "--task-file", "-", "--format", "json"])
        .write_stdin("A".repeat(65537))
        .assert()
        .code(2)
        .stdout("");
    let bytes = run(
        &dir,
        &["pack", "--task-file", "-", "--format", "json", "--stats"],
    )
    .write_stdin("Retry secret-query")
    .output()
    .unwrap();
    assert!(bytes.status.success());
    assert!(!String::from_utf8_lossy(&bytes.stdout).contains("secret-query"));
    let stats = String::from_utf8(bytes.stderr).unwrap();
    assert!(stats.contains("bytes") && !stats.contains("secret-query"));
}
