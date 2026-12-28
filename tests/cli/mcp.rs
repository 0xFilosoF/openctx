use {
    super::*,
    std::{
        io::{BufRead, BufReader, Write},
        process::{Child, Command as Process, Stdio},
        sync::mpsc::{self, Receiver},
        time::Duration,
    },
    wait_timeout::ChildExt,
};

const MODERN: &str = "2026-07-28";
const LEGACY: &str = "2025-11-25";

struct Client {
    child: Child,
    lines: Receiver<String>,
    version: &'static str,
    serial: u32,
}

impl Client {
    fn start(cwd: &Path, version: &'static str, extra: &[&str]) -> Self {
        let mut child = Process::new(binary())
            .current_dir(cwd)
            .arg("mcp")
            .args(extra)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let (tx, lines) = mpsc::channel();
        let stream = child.stdout.take().unwrap();
        std::thread::spawn(move || {
            for line in BufReader::new(stream).lines() {
                if tx.send(line.unwrap()).is_err() {
                    break;
                }
            }
        });
        let mut c = Self {
            child,
            lines,
            version,
            serial: 0,
        };
        let info = if version == MODERN {
            let info = c.rpc("server/discover", json!({}));
            assert_eq!(
                info["supportedVersions"],
                json!(["2025-06-18", LEGACY, MODERN])
            );
            assert_eq!(info["resultType"], "complete");
            info
        } else {
            let info=c.rpc("initialize",json!({"protocolVersion":version,"capabilities":{},"clientInfo":{"name":"fixture","version":"1"}}));
            assert_eq!(info["protocolVersion"], version);
            c.send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
            info
        };
        assert_eq!(info["capabilities"], json!({"tools":{}}));
        assert!(
            info["instructions"]
                .as_str()
                .unwrap()
                .contains("openctx_pack")
        );
        c
    }
    fn send(&mut self, data: Value) {
        writeln!(self.child.stdin.as_mut().unwrap(), "{data}").unwrap();
    }
    #[track_caller]
    fn read(&mut self) -> Value {
        let text = self
            .lines
            .recv_timeout(Duration::from_secs(15))
            .expect("MCP reply");
        serde_json::from_str(&text).unwrap()
    }
    fn rpc(&mut self, method: &str, mut params: Value) -> Value {
        if self.version == MODERN {
            params["_meta"] = json!({"io.modelcontextprotocol/protocolVersion":MODERN,
                "io.modelcontextprotocol/clientInfo":{"name":"fixture","version":"1"},
                "io.modelcontextprotocol/clientCapabilities":{}});
        }
        self.serial += 1;
        self.send(json!({"jsonrpc":"2.0","method":method,"id":self.serial,"params":params}));
        let v = self.read();
        assert_eq!(v["id"], self.serial, "{v}");
        assert!(v.get("error").is_none(), "{v}");
        v["result"].clone()
    }
    fn call(&mut self, name: &str, args: Value, error: bool) -> Value {
        let v = self.rpc("tools/call", json!({"name":name,"arguments":args}));
        assert_eq!(v["isError"], error, "{v}");
        let result = &v["structuredContent"];
        assert_eq!(
            serde_json::from_str::<Value>(v["content"][0]["text"].as_str().unwrap()).unwrap(),
            *result
        );
        result.clone()
    }
    fn finish(&mut self) {
        drop(self.child.stdin.take());
        let status = self
            .child
            .wait_timeout(Duration::from_secs(10))
            .unwrap()
            .expect("EOF shutdown");
        assert!(status.success());
        assert_eq!(
            BufReader::new(self.child.stderr.take().unwrap())
                .lines()
                .count(),
            0
        );
    }
}
impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn discovery_and_initialization_deliver_the_cli_packet() {
    let source = delivery();
    let expected = ok(
        &source,
        &["pack", "--path", "src/delivery/a", "--as-of", CLOCK],
    );
    let clients: Vec<_> = [MODERN, LEGACY, "2025-06-18"]
        .into_iter()
        .map(|version| {
            std::thread::spawn(move || {
                let mut client = Client::start(&delivery(), version, &["--as-of", CLOCK]);
                let tools = client.rpc("tools/list", json!({}));
                let list = tools["tools"].as_array().unwrap();
                assert_eq!(list.len(), 4);
                for tool in list {
                    assert_eq!(tool["annotations"]["readOnlyHint"], true);
                    assert_eq!(tool["inputSchema"]["additionalProperties"], false);
                }
                let packet =
                    client.call("openctx_pack", json!({"paths":["src/delivery/a"]}), false);
                let id = &packet["items"][0]["id"];
                let full = client.call(
                    "openctx_get",
                    json!({"id":id,"expect_snapshot":packet["snapshot_id"]}),
                    false,
                );
                assert_eq!(full["body"], packet["items"][0]["text"]);
                assert_eq!(full["as_of"], CLOCK);
                let search =
                    client.call("openctx_search", json!({"query":"retry","limit":1}), false);
                assert_eq!(search["matches"][0]["id"], *id);
                let impact =
                    client.call("openctx_impact", json!({"paths":["src/delivery/a"]}), false);
                assert_eq!(impact["direct"][0]["id"], *id);
                client.finish();
                packet
            })
        })
        .collect();
    for client in clients {
        assert_eq!(client.join().unwrap(), expected);
    }
}

#[test]
fn tools_reject_authority_and_refresh_eligibility() {
    let dir = project();
    let cwd = dir.path();
    rule(cwd, "a", "x-openctx-paths: [src/**]\n", "value");
    rule(cwd, "b", "x-openctx-paths: [src/**]\n", "extra");
    let mut c = Client::start(cwd, LEGACY, &[]);
    let v = c.call(
        "openctx_pack",
        json!({"paths":["src/a"],"max_items":1}),
        false,
    );
    assert_eq!(v["outcome"], "partial");
    for key in [
        "root",
        "config",
        "base",
        "only",
        "as_of",
        "allow_partial",
        "min_trust",
        "allow_stale",
        "allow_drafts",
        "command",
    ] {
        assert_eq!(
            c.call("openctx_pack", json!({"task":"retry",key:"x"}), true)["code"],
            "USAGE"
        );
    }
    c.call("openctx_impact", json!({"paths":["../file"]}), true);
    c.call("openctx_search", json!({"query":"x","limit":51}), true);
    c.call("openctx_get", json!({"id":"local:a","original":true}), true);
    c.call(
        "openctx_pack",
        json!({"task":"retry","max_bytes":262145}),
        true,
    );
    rule(cwd, "a", "status: draft\n", "private value");
    let stale = c.call(
        "openctx_get",
        json!({"id":"local:a","expect_snapshot":v["snapshot_id"]}),
        true,
    );
    assert_eq!(stale["exit"], 6);
    let hidden = c.call("openctx_get", json!({"id":"local:a"}), true);
    assert!(!hidden.to_string().contains("private"));
    assert_eq!(hidden["exit"], 4);
    rule(cwd, "a", "", &"Z".repeat(262145));
    let large = c.call("openctx_get", json!({"id":"local:a"}), true);
    assert_eq!(large["code"], "LIMIT_EXCEEDED");
    assert!(large.to_string().len() < 512);
    write(
        cwd,
        "openctx.toml",
        include_str!("../../fixtures/policy/openctx.toml"),
    );
    assert_eq!(c.call("openctx_pack", json!({"task":"x"}), true)["exit"], 6);
    c.finish();
    let mut pinned = Client::start(cwd, LEGACY, &["--as-of", CLOCK]);
    assert_eq!(
        pinned.call("openctx_pack", json!({"paths":["src/delivery/a"]}), true)["exit"],
        4
    );
    rule(cwd, "a", "", "updated");
    assert_eq!(
        pinned.call("openctx_search", json!({"query":"updated"}), true)["exit"],
        6
    );
    pinned.finish();
}

#[test]
fn malformed_messages_cancellation_and_eof_are_bounded() {
    let dir = project();
    let cwd = dir.path();
    let mut c = Client::start(cwd, LEGACY, &["--min-trust", "human-reviewed"]);
    writeln!(c.child.stdin.as_mut().unwrap(), "garbage").unwrap();
    c.send(json!({"jsonrpc":"2.0","id":9,"method":false}));
    assert_eq!(c.read()["error"]["code"], -32600);
    writeln!(c.child.stdin.as_mut().unwrap(),r#"{{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{{"name":"openctx_pack","arguments":{{"task":"{}"}}}}}}"#,"x".repeat(140000)).unwrap();
    assert_eq!(c.read()["error"]["code"], -32600);
    rule(cwd, "large", "", &"never expose ".repeat(60000));
    c.send(json!({"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":"openctx_pack","arguments":{"task":"large"}}}));
    c.send(json!({"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":11}}));
    // A cancelled request has no response. The next frame is the ping reply.
    c.rpc("ping", json!({}));
    assert_eq!(
        c.call("openctx_get", json!({"id":"local:large"}), true)["exit"],
        4
    );
    c.finish();
    run(cwd, &["mcp"])
        .write_stdin("")
        .assert()
        .success()
        .stdout("")
        .stderr("");
}

#[test]
fn pack_errors_explain_how_to_retry_without_echoing_arguments() {
    let dir = project();
    let mut c = Client::start(dir.path(), LEGACY, &[]);
    for args in [
        json!({"known_paths":["secret"]}),
        json!({"query":"secret"}),
        json!({"paths":["/secret"]}),
        json!({"paths":["."]}),
    ] {
        let v = c.call("openctx_pack", args, true);
        assert_eq!(v["code"], "USAGE");
        assert!(v["message"].as_str().unwrap().contains("src/send.rs"));
        assert!(!v.to_string().contains("secret"));
    }
    c.call(
        "openctx_pack",
        json!({"task":"change retries","paths":["src/send.rs"]}),
        false,
    );
    c.finish();
}

#[test]
fn managed_config_keeps_the_workspace_anchor_and_restart_boundary() {
    let dir = tempdir().unwrap();
    let cwd = dir.path();
    ok(cwd, &["init", "--empty"]);
    rule(cwd, "read", "x-openctx-paths: [src/**]\n", "Managed.");
    let mut client = Client::start(cwd, LEGACY, &[]);
    let call = json!({"paths":["src/a.rs"]});
    assert_eq!(
        client.call("openctx_pack", call.clone(), false)["items"][0]["id"],
        "local:read"
    );
    write(
        cwd,
        ".openctx/config.toml",
        "schema=1\n[[bundles]]\nalias='other'\nroot='.openctx/knowledge'\n",
    );
    assert_eq!(client.call("openctx_pack", call, true)["exit"], 6);
    client.finish();
}

#[test]
fn empty_draft_guidance_preserves_cli_evidence_and_respects_review() {
    let dir = tempdir().unwrap();
    let cwd = dir.path();
    ok(cwd, &["init", "--empty"]);
    let fields = "title: Confidential\nx-openctx-paths: [src/send.rs]\n";
    rule(
        cwd,
        "private",
        &format!("status: draft\n{fields}"),
        "Internal text.",
    );
    for version in [MODERN, LEGACY] {
        let mut c = Client::start(cwd, version, &["--as-of", CLOCK]);
        for (name, args, cli) in [
            (
                "openctx_pack",
                json!({"paths":["src/send.rs"]}),
                vec!["pack", "--path", "src/send.rs"],
            ),
            (
                "openctx_search",
                json!({"query":"unrelated"}),
                vec!["search", "unrelated"],
            ),
        ] {
            let v = c.rpc("tools/call", json!({"name":name,"arguments":args}));
            let expected = ok(cwd, &[&cli[..], &["--as-of", CLOCK]].concat());
            assert_eq!(v["isError"], false);
            assert_eq!(v["structuredContent"], expected);
            assert_eq!(v["content"][0]["text"], expected.to_string());
            assert_eq!(expected["outcome"], "empty");
            let hint = v["content"][1]["text"].as_str().unwrap();
            assert!(hint.contains("openctx search TERM --all-statuses"));
            for hidden in ["Confidential", "Internal text", "private", "unrelated"] {
                assert!(!v.to_string().contains(hidden));
            }
        }
        let hidden = c.call("openctx_get", json!({"id":"local:private"}), true);
        assert_eq!(hidden["code"], "NO_MATCH");
        assert_eq!(hidden["exit"], 4);
        let message = hidden["message"].as_str().unwrap();
        assert!(message.contains("openctx pack --allow-drafts --require ID"));
        assert!(!message.contains("Internal text"));
        let required = c.call("openctx_pack", json!({"required":["local:private"]}), true);
        assert_eq!(required["code"], "REQUIRED_UNAVAILABLE");
        c.finish();
    }

    ok(cwd, &["check", "--strict"]);
    let audit = ok(
        cwd,
        &["pack", "--allow-drafts", "--require", "local:private"],
    );
    assert_eq!(audit["items"][0]["text"], "Internal text.");
    let mut c = Client::start(cwd, MODERN, &[]);
    c.call("openctx_get", json!({"id":"local:private"}), true);
    rule(cwd, "private", fields, "Reviewed behavior.");
    let response = c.rpc(
        "tools/call",
        json!({"name":"openctx_pack","arguments":{"paths":["src/send.rs"]}}),
    );
    assert_eq!(response["content"].as_array().unwrap().len(), 1);
    assert_eq!(
        response["structuredContent"]["items"][0]["text"],
        "Reviewed behavior."
    );
    c.finish();
}

#[test]
fn draft_hints_follow_host_defaults_and_omissions() {
    let dir = project();
    let cwd = dir.path();
    let args = json!({"name":"openctx_pack","arguments":{"paths":["src/send.rs"]}});
    let mut c = Client::start(cwd, LEGACY, &[]);
    assert_eq!(
        c.rpc("tools/call", args.clone())["content"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    rule(cwd, "other", "", "Other.");
    rule(
        cwd,
        "wip",
        "status: draft\nx-openctx-paths: [src/send.rs]\n",
        "Proposed.",
    );
    let matched = c.rpc("tools/call", args.clone());
    assert_eq!(matched["structuredContent"]["omitted"]["draft"], 1);
    assert_eq!(matched["content"].as_array().unwrap().len(), 2);
    let unrelated = c.rpc(
        "tools/call",
        json!({"name":"openctx_search","arguments":{"query":"unrelated"}}),
    );
    assert_eq!(unrelated["content"].as_array().unwrap().len(), 1);
    rule(
        cwd,
        "old",
        "status: deprecated\nsuperseded_by: /wip.md\n",
        "Old.",
    );
    let redirected = c.call("openctx_get", json!({"id":"local:old"}), true);
    assert!(
        redirected["message"]
            .as_str()
            .unwrap()
            .contains("--allow-drafts")
    );
    assert!(!redirected.to_string().contains("wip"));
    rule(cwd, "expired", "stale_after: '2020-01-01'\n", "Expired.");
    let expired = c.call("openctx_get", json!({"id":"local:expired"}), true);
    assert!(expired["message"].as_str().unwrap().contains("stale"));
    assert!(!expired.to_string().contains("--allow-drafts"));
    c.finish();

    let config = fs::read_to_string(cwd.join("openctx.toml")).unwrap();
    write(
        cwd,
        "openctx.toml",
        &format!("{config}\n[selection]\nallow_drafts=true\nmin_trust='human-reviewed'\n"),
    );
    let mut c = Client::start(cwd, LEGACY, &[]);
    let blocked = c.rpc("tools/call", args);
    assert_eq!(blocked["structuredContent"]["outcome"], "empty");
    assert_eq!(blocked["content"].as_array().unwrap().len(), 1);
    let denied = c.call("openctx_get", json!({"id":"local:wip"}), true);
    assert!(denied["message"].as_str().unwrap().contains("trust"));
    assert!(!denied.to_string().contains("--allow-drafts"));
    c.finish();
}

#[test]
fn draft_guidance_preserves_server_and_project_review_requirements() {
    let dir = project();
    let cwd = dir.path();
    rule(
        cwd,
        "wip",
        "status: draft\nx-openctx-paths: [src/send.rs]\n",
        "Unapproved.",
    );
    for server_floor in [true, false] {
        let options: &[&str] = if server_floor {
            &["--min-trust", "human-reviewed"]
        } else {
            let config = fs::read_to_string(cwd.join("openctx.toml")).unwrap();
            write(
                cwd,
                "openctx.toml",
                &format!("{config}\n[selection]\nmin_trust='machine-confirmed'\n"),
            );
            &[]
        };
        let mut c = Client::start(cwd, LEGACY, options);
        let empty = c.rpc(
            "tools/call",
            json!({"name":"openctx_pack","arguments":{"paths":["src/send.rs"]}}),
        );
        assert_eq!(empty["structuredContent"]["outcome"], "empty");
        let denied = c.call("openctx_get", json!({"id":"local:wip"}), true);
        assert_eq!(denied["code"], "NO_MATCH");
        for hint in [&empty["content"][1]["text"], &denied["message"]] {
            let text = hint.as_str().unwrap();
            assert!(text.contains("owner"), "{text}");
            assert!(!text.contains("--all-statuses") && !text.contains("--allow-drafts"));
            assert!(!text.contains("Unapproved."));
        }
        c.finish();
    }
}

#[test]
fn a_draft_at_its_deadline_needs_review_before_preview() {
    let dir = project();
    let cwd = dir.path();
    rule(
        cwd,
        "wip",
        "status: draft\nstale_after: '2026-12-01'\n",
        "Unapproved.",
    );
    let mut c = Client::start(cwd, MODERN, &["--as-of", CLOCK]);
    let denied = c.call("openctx_get", json!({"id":"local:wip"}), true);
    assert_eq!(denied["code"], "NO_MATCH");
    assert!(!denied.to_string().contains("--allow-drafts"));
    assert!(denied["message"].as_str().unwrap().contains("owner"));
    c.finish();
}
