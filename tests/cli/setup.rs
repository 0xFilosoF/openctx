use super::*;

fn contents(root: &Path, path: &str) -> String {
    fs::read_to_string(root.join(path)).unwrap()
}

#[test]
fn empty_connected_and_repeatable_setup() {
    let dir = tempdir().unwrap();
    let cwd = dir.path();
    assert_eq!(ok(cwd, &["status"])["state"], "missing");
    let preview = ok(cwd, &["add", "codex", "--dry-run"]);
    assert_eq!(preview, ok(cwd, &["add", "codex", "--dry-run"]));
    assert_eq!(preview["planned"], true);
    assert_eq!(fs::read_dir(cwd).unwrap().count(), 0);
    let response = run(cwd, &["add", "codex"]).assert().success();
    let text = std::str::from_utf8(&response.get_output().stdout).unwrap();
    assert!(text.contains("Configured · no project rules yet"));
    assert!(
        text.contains("status: draft") && text.contains("test") && text.contains("source lines")
    );
    assert_eq!(
        fs::read_dir(cwd.join(".openctx/knowledge"))
            .unwrap()
            .count(),
        0
    );
    let v = ok(cwd, &["add", "codex"]);
    assert_eq!(v["changed"], false);
    assert_eq!(v["changes"], json!({}));
    assert_eq!(v, ok(cwd, &["add", "codex"]));
    assert_eq!(v["clients"]["codex"]["capabilities"]["mcp"], "configured");
    assert_eq!(v["clients"]["codex"]["capabilities"]["reader"], "verified");
    rule(cwd, "a", "status: draft\n", "pending");
    rule(cwd, "z", "", "private words");
    let status = ok(cwd, &["status"]);
    assert_eq!(status["eligible_rules"], 1);
    assert_eq!(status["verified_id"], "local:z");
    assert!(!status.to_string().contains("private words"));
    assert_eq!(status["state"], "verified");
    assert_eq!(ok(cwd, &["remove", "codex", "--dry-run"])["planned"], true);
    assert_eq!(status, ok(cwd, &["status"]));
    ok(cwd, &["remove", "codex"]);
    assert!(
        cwd.join(".openctx/config.toml").is_file() && cwd.join(".openctx/knowledge/z.md").is_file()
    );
    for path in [
        ".openctx/clients.json",
        ".codex/config.toml",
        ".codex/hooks.json",
        ".agents/skills/openctx-author/SKILL.md",
    ] {
        assert!(!cwd.join(path).exists(), "{path}");
    }
    assert_eq!(ok(cwd, &["remove", "codex"])["changed"], false);
}

#[test]
fn respects_nested_projects_boundaries_spaces_and_ambiguous_roots() {
    let dir = project();
    let outer = dir.path();
    let root = outer.join("sub project");
    write(&root, ".git", "gitdir: ../linked");
    let deep = root.join("src/nested");
    fs::create_dir_all(&deep).unwrap();
    for dir in ["one", "two words"] {
        write(
            &root,
            &format!("{dir}/index.md"),
            "---\nokf_version: '0.3'\n---\n# Index\n\n* [Retry](retry.md) - Test.\n",
        );
    }
    write(&root, "two words/retry.md", "---\ntype: Rule\n---\nTest\n");
    write(&root, "README.md", "ordinary");
    response(&deep, &["add", "claude"], 2);
    response(&deep, &["add", "claude", "--root", "absent"], 2);
    let v = ok(&deep, &["add", "claude", "--root", "two words", "--no-mcp"]);
    assert_eq!(v["verified_id"], "local:retry");
    assert_eq!(
        ok(&deep, &["add", "claude", "--root", "two words", "--no-mcp"])["changed"],
        false
    );
    assert_eq!(contents(&root, "README.md"), "ordinary");
    assert!(!root.join(".mcp.json").exists());
    assert!(!outer.join(".claude").exists());
    response(&deep, &["add", "codex", "--root", "one"], 2);
    let config = contents(&root, ".openctx/config.toml").replace("local", "team");
    write(&root, ".openctx/config.toml", &config);
    let again = ok(&deep, &["add", "codex"]);
    assert_eq!(again["verified_id"], "team:retry");
    assert_eq!(contents(&root, ".openctx/config.toml"), config);
    fs::create_dir(deep.join("rules")).unwrap();
    write(
        &deep,
        "openctx.toml",
        "schema=1\n[[bundles]]\nalias='nested'\nroot='rules'\n",
    );
    let nested = ok(&deep, &["add", "pi"]);
    assert_eq!(nested["bundles"][0]["alias"], "nested");
    assert!(
        deep.join(".agents/skills/openctx-workflow/SKILL.md")
            .exists()
    );
}

#[test]
fn conflicts_abort_before_the_first_write_and_hand_edits_survive() {
    let dir = tempdir().unwrap();
    let cwd = dir.path();
    let skill = ".agents/skills/openctx-workflow/SKILL.md";
    write(cwd, skill, "mine");
    response(cwd, &["add", "codex"], 7);
    assert!(!cwd.join("openctx.toml").exists());
    assert!(!cwd.join(".agents/skills/openctx-author").exists());
    assert!(!cwd.join(".openctx").exists());
    fs::remove_file(cwd.join(skill)).unwrap();
    write(
        cwd,
        ".codex/config.toml",
        "[mcp_servers.openctx]\ncommand='other'\n",
    );
    response(cwd, &["add", "codex", "--dry-run"], 7);
    assert!(!cwd.join(".openctx").exists());
    fs::remove_file(cwd.join(".codex/config.toml")).unwrap();
    ok(cwd, &["add", "codex"]);
    write(cwd, skill, "my edits");
    write(
        cwd,
        ".codex/config.toml",
        "[mcp_servers.openctx]\ncommand='custom'\n",
    );
    let status = ok(cwd, &["status"]);
    assert_eq!(status["state"], "degraded");
    assert_eq!(
        status["clients"]["codex"]["capabilities"]["reader"],
        "degraded"
    );
    let removed = ok(cwd, &["remove", "codex"]);
    assert_eq!(removed["preserved"], json!([skill, ".codex/config.toml"]));
    assert_eq!(contents(cwd, skill), "my edits");
    assert!(contents(cwd, ".codex/config.toml").contains("custom"));
}

#[test]
fn shared_and_preinstalled_skills_are_not_claimed_or_deleted() {
    let dir = tempdir().unwrap();
    let cwd = dir.path();
    let path = ".agents/skills/openctx-author/SKILL.md";
    let existing = include_str!("../../skills/openctx-author/SKILL.md");
    write(cwd, path, existing);
    ok(cwd, &["add", "codex"]);
    ok(cwd, &["add", "opencode"]);
    let pi = ok(cwd, &["add", "pi"]);
    assert_eq!(pi["clients"]["pi"]["capabilities"]["mcp"], "configured");
    ok(cwd, &["remove", "codex"]);
    ok(cwd, &["remove", "pi"]);
    ok(cwd, &["skill", "check", "--target", "agents"]);
    ok(cwd, &["remove", "opencode"]);
    assert_eq!(contents(cwd, path), existing);
    assert!(
        !cwd.join(".agents/skills/openctx-workflow/SKILL.md")
            .exists()
    );
}

#[test]
fn configuration_round_trip_keeps_comments_hooks_and_other_servers() {
    let dir = tempdir().unwrap();
    let cwd = dir.path();
    let files = [
        (
            ".codex/config.toml",
            "# preferences\n[mcp_servers.notes]\ncommand='notes' # user\n",
        ),
        (
            ".mcp.json",
            r#"{ "mcpServers": { "notes":{"command":"notes"} } }"#,
        ),
        (
            "opencode.jsonc",
            "{\n// preserve\n\"mcp\":{\"notes\":{\"type\":\"local\"},},\n}\n",
        ),
        (
            ".claude/settings.json",
            r#"{"hooks":{"PreToolUse":[{"matcher":"Edit","hooks":[{"type":"command","command":"review"}]}]},"env":{"other":"keep"}}"#,
        ),
        (".codex/hooks.json", r#"{ "hooks": {"PostToolUse": []} }"#),
    ];
    for (name, data) in files {
        write(cwd, name, data);
    }
    for client in ["codex", "claude", "opencode"] {
        ok(cwd, &["add", client]);
        assert_eq!(ok(cwd, &["add", client])["changed"], false);
    }
    assert!(contents(cwd, "opencode.jsonc").contains("// preserve"));
    assert!(contents(cwd, ".claude/settings.json").contains("\"review\""));
    assert!(!contents(cwd, ".openctx/clients.json").contains("notes"));
    let file = contents(cwd, ".codex/config.toml");
    write(cwd, ".codex/config.toml", &format!("{file}# hand edit\n"));
    for client in ["codex", "claude", "opencode"] {
        let v = ok(cwd, &["remove", client]);
        assert_eq!(v["preserved"], json!([]));
    }
    for (name, data) in files {
        let suffix = if name.ends_with("config.toml") {
            "# hand edit\n"
        } else {
            ""
        };
        assert_eq!(contents(cwd, name), format!("{data}{suffix}"), "{name}");
    }
}

#[test]
fn cli_only_switch_and_strict_settings_validation() {
    let dir = project();
    let cwd = dir.path();
    ok(cwd, &["add", "claude"]);
    ok(cwd, &["add", "claude", "--no-mcp"]);
    assert!(!cwd.join(".mcp.json").exists());
    assert!(!contents(cwd, ".claude/settings.json").contains("PostToolUse"));
    ok(cwd, &["add", "claude", "--no-hooks"]);
    assert!(!cwd.join(".claude/settings.json").exists());
    assert!(cwd.join(".mcp.json").exists());
    ok(cwd, &["remove", "claude"]);
    for bad in [
        "{bad}",
        "{\"mcpServers\":null}",
        "{\"mcpServers\":{},\"mcpServers\":{}}",
    ] {
        write(cwd, ".mcp.json", bad);
        response(cwd, &["add", "claude"], 7);
        assert_eq!(contents(cwd, ".mcp.json"), bad);
    }
    write(
        cwd,
        "openctx.toml",
        "schema=1\n[[bundles]]\nalias='local'\nroot='.'\n",
    );
    response(cwd, &["add", "codex"], 2);
}

#[cfg(unix)]
#[test]
fn read_only_and_symlink_boundaries() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let d = tempdir().unwrap();
    let cwd = d.path();
    let outside = tempdir().unwrap();
    symlink(outside.path(), cwd.join(".agents")).unwrap();
    response(cwd, &["add", "codex"], 3);
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
    fs::remove_file(cwd.join(".agents")).unwrap();
    fs::set_permissions(cwd, fs::Permissions::from_mode(0o555)).unwrap();
    if fs::write(cwd.join("probe"), "").is_err() {
        ok(cwd, &["add", "codex", "--dry-run"]);
        response(cwd, &["add", "codex"], 3);
        assert_eq!(fs::read_dir(cwd).unwrap().count(), 0);
    }
    fs::set_permissions(cwd, fs::Permissions::from_mode(0o755)).unwrap();
}

fn hook(cwd: &Path, client: &str, event: Value) -> Value {
    let session_dir = cwd.join(".session");
    fs::create_dir_all(&session_dir).unwrap();
    let output = run(cwd, &["hook", client])
        .env("TMPDIR", &session_dir)
        .env("TEMP", &session_dir)
        .env("TMP", &session_dir)
        .write_stdin(event.to_string())
        .assert()
        .success();
    serde_json::from_slice(&output.get_output().stdout).unwrap()
}

#[test]
fn first_edit_hook_covers_real_paths_and_reuses_only_current_evidence() {
    let dir = project();
    let cwd = dir.path();
    rule(cwd, "retry", "x-openctx-paths: [src/**]\n", "receipt");
    let mut event = json!({"session_id":"fixture","hook_event_name":"PreToolUse","tool_name":"Edit",
        "tool_input":{"file_path":cwd.join("src/a $x.rs")}});
    let v = hook(cwd, "claude", event.clone());
    assert!(
        v["hookSpecificOutput"]["additionalContext"]
            .as_str()
            .is_some_and(|text| text.contains("receipt")),
        "{v}"
    );
    event["cwd"] = json!(cwd);
    assert_eq!(hook(cwd, "claude", event.clone()), json!({}));
    rule(cwd, "retry", "x-openctx-paths: [src/**]\n", "updated");
    assert!(
        hook(cwd, "claude", event.clone())
            .to_string()
            .contains("updated")
    );
    event["tool_input"]["file_path"] = json!("src/b");
    assert!(
        hook(cwd, "claude", event.clone())
            .to_string()
            .contains("updated")
    );
    event["tool_input"]["file_path"] = json!("../outside");
    assert_eq!(
        hook(cwd, "claude", event.clone())["hookSpecificOutput"]["permissionDecision"],
        "deny"
    );
    event["tool_name"] = json!("Bash");
    assert_eq!(hook(cwd, "claude", event), json!({}));
    let patch = json!({"session_id":"fixture","hook_event_name":"PreToolUse","tool_name":"apply_patch",
        "tool_input":{"command":"*** Begin Patch\n*** Update File: lib.rs\n*** Move to: src/a.rs\n*** End Patch"}});
    assert_eq!(
        hook(cwd, "codex", patch.clone())["hookSpecificOutput"]["permissionDecision"],
        "deny"
    );
    assert_eq!(hook(cwd, "codex", patch.clone()), json!({}));
    write(
        cwd,
        "openctx.toml",
        include_str!("../../fixtures/policy/openctx.toml"),
    );
    let event = json!({"session_id":"fixture","hook_event_name":"PreToolUse","tool_name":"Write","tool_input":{"file_path":"src/delivery/a"}});
    for _ in 0..2 {
        let result = hook(cwd, "claude", event.clone());
        assert_eq!(result["hookSpecificOutput"]["permissionDecision"], "deny");
        assert!(result.to_string().contains("REQUIRED_UNAVAILABLE"));
    }
    write(
        cwd,
        "knowledge/rules/retry.md",
        include_str!("../../fixtures/policy/reviewed.md"),
    );
    let packet = ok(cwd, &["pack", "--path", "src/delivery/a"]);
    let post = json!({"session_id":"fixture","hook_event_name":"PostToolUse","tool_name":"mcp__openctx__openctx_pack","tool_input":{"paths":["src/delivery/a"]},"tool_response":{"structuredContent":packet}});
    assert_eq!(hook(cwd, "claude", post), json!({}));
    assert_eq!(hook(cwd, "claude", event), json!({}));
}

#[cfg(unix)]
#[test]
fn host_paths_can_use_an_alias_for_the_parent_of_a_workspace() {
    let temp = tempdir().unwrap();
    let root = temp.path().join("real/project");
    let alias = temp.path().join("alias/project");
    fs::create_dir_all(root.join("src")).unwrap();
    fs::create_dir_all(temp.path().join("other/project/src")).unwrap();
    std::os::unix::fs::symlink(temp.path().join("real"), temp.path().join("alias")).unwrap();
    fs::create_dir(root.join("knowledge")).unwrap();
    let bundle = alias.join("knowledge");
    ok(
        &root,
        &["add", "claude", "--root", bundle.to_str().unwrap()],
    );
    rule(&root, "retry", "x-openctx-paths: [src/**]\n", "receipt");
    let mut event = json!({"session_id":"fixture","hook_event_name":"PreToolUse","tool_name":"Write",
        "tool_input":{"file_path":alias.join("src/new/file.rs")}});
    let result = hook(&root, "claude", event.clone());
    assert!(
        result["hookSpecificOutput"]["additionalContext"]
            .as_str()
            .is_some_and(|text| text.contains("receipt")),
        "{result}"
    );
    event["cwd"] = json!(alias.join("src"));
    event["tool_input"]["file_path"] = json!("new/file.rs");
    assert_eq!(hook(&root, "claude", event.clone()), json!({}));
    for outside in [
        alias.join("src/../other.rs"),
        temp.path().join("other/project/src/elsewhere.rs"),
    ] {
        event["tool_input"]["file_path"] = json!(outside);
        assert_eq!(
            hook(&root, "claude", event.clone())["hookSpecificOutput"]["permissionDecision"],
            "deny"
        );
    }
    event["cwd"] = json!(temp.path().join("other/project"));
    event["tool_input"]["file_path"] = json!("src/new/file.rs");
    assert_eq!(
        hook(&root, "claude", event)["hookSpecificOutput"]["permissionDecision"],
        "deny"
    );
    assert!(!root.join("src/new").exists());
}

#[test]
fn setup_leaves_global_client_directories_alone_even_inside_a_project() {
    for (client, variable, relative) in [
        ("codex", "CODEX_HOME", ".codex"),
        ("claude", "CLAUDE_CONFIG_DIR", ".claude"),
        ("pi", "PI_CODING_AGENT_DIR", ".pi"),
        ("opencode", "OPENCODE_CONFIG", "opencode.json"),
    ] {
        let d = tempdir().unwrap();
        let cwd = d.path();
        let settings = cwd.join(relative);
        run(cwd, &["add", client])
            .env(variable, &settings)
            .assert()
            .code(3);
        assert!(fs::read_dir(cwd).unwrap().next().is_none());
        ok(cwd, &["add", client]);
        let before = ok(cwd, &["status"]);
        run(cwd, &["remove", client])
            .env(variable, &settings)
            .assert()
            .code(3);
        assert_eq!(ok(cwd, &["status"]), before);
        assert!(settings.exists());
        ok(cwd, &["remove", client]);
    }
}

#[cfg(unix)]
#[test]
fn replacing_existing_client_settings_keeps_private_access_bits() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempdir().unwrap();
    let cwd = d.path();
    for (client, path, text, mode) in [
        ("codex", ".codex/config.toml", "# private\n", 0o600),
        ("claude", ".claude/settings.json", "{\"env\":{}}\n", 0o640),
    ] {
        write(cwd, path, text);
        let file = cwd.join(path);
        fs::set_permissions(&file, fs::Permissions::from_mode(mode)).unwrap();
        for action in ["add", "remove"] {
            ok(cwd, &[action, client]);
            assert_eq!(
                fs::metadata(&file).unwrap().permissions().mode() & 0o777,
                mode
            );
        }
        assert_eq!(contents(cwd, path), text);
    }
}

#[test]
fn first_setup_collects_committed_sources_and_keeps_drafts_out_of_delivery() {
    use super::git::{commit, git};
    if std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    let base = tempdir().unwrap();
    let repo = base.path().join("repo");
    fs::create_dir(&repo).unwrap();
    git(&repo, &["init", "-q"]);
    write(&repo, "GLOSSARY.md", "A private definition.");
    write(&repo, "docs/adr/001.md", "A decision.");
    write(&repo, "src/pay.py", "def pay(): pass");
    write(
        &repo,
        "tests/test_pay.py",
        "def test_order():\n    assert True\n",
    );
    commit(&repo, "private message");
    let linked = base.path().join("linked");
    git(&repo, &["worktree", "add", "--detach", "../linked", "HEAD"]);
    write(&repo, "tests/test_pay.py", "def test_uncommitted(): pass");
    write(&repo, "docs/untracked.md", "new");
    let preview = ok(&repo.join("src"), &["init", "--dry-run"]);
    assert_eq!(preview["drafts"], 3);
    assert!(!repo.join(".openctx").exists());
    let created = ok(&repo, &["init"]);
    assert_eq!(preview["files"], created["files"]);
    assert_eq!(
        created["collection"]["head"],
        git(&repo, &["rev-parse", "HEAD"])
    );
    assert_eq!(created["collection"]["shallow"], false);
    assert_eq!(created["collection"]["truncated"], false);
    assert_eq!(ok(&repo, &["init"])["changed"], false);
    let status = ok(&repo, &["status"]);
    assert_eq!(status["drafts"], 3);
    assert_eq!(status["eligible_rules"], 0);
    assert!(
        status["next_action"]
            .as_str()
            .unwrap()
            .contains("--original")
    );
    assert_eq!(ok(&repo, &["check", "--strict"])["counts"]["info"], 3);
    assert_eq!(
        ok(&repo, &["pack", "--path", "src/pay.py"])["outcome"],
        "empty"
    );
    let packet = ok(
        &repo.join("src"),
        &["pack", "--allow-drafts", "--path", "src/pay.py"],
    );
    assert_eq!(ids(&packet).len(), 3);
    let text = packet.to_string();
    assert!(text.contains("test_order"));
    for secret in [
        "test_uncommitted",
        "private definition",
        "private message",
        "untracked.md",
    ] {
        assert!(!text.contains(secret));
    }
    let attached = ok(&linked.join("src"), &["add", "codex"]);
    assert_eq!(attached["collection"], created["collection"]);
    assert_eq!(ok(&linked, &["add", "codex"])["changed"], false);
    assert_eq!(ok(&linked, &["remove", "codex"])["changed"], true);
    assert_eq!(ok(&linked, &["status"])["drafts"], 3);
}

#[test]
fn empty_mode_new_and_legacy_configs_and_ambiguous_stores() {
    for root in [
        ".openctx",
        ".openctx/config.toml/child",
        ".openctx/clients.json",
    ] {
        let d = tempdir().unwrap();
        response(d.path(), &["init", "--root", root], 2);
        assert!(!d.path().join(".openctx").exists());
    }
    for command in [&["init", "--empty"][..], &["add", "codex", "--empty"]] {
        let dir = tempdir().unwrap();
        let cwd = dir.path();
        write(cwd, ".git", "gitdir: missing");
        let value = ok(cwd, command);
        assert!(value["collection"].is_null());
        assert_eq!(value["drafts"], 0);
        assert!(cwd.join(".openctx/config.toml").is_file());
        assert!(cwd.join(".openctx/knowledge").is_dir());
        assert!(!cwd.join("openctx.toml").exists());
        rule(cwd, "topic", "", "Useful");
        let config = ".openctx/config.toml";
        assert_eq!(
            ok(cwd, &["check", "--config", config])["counts"]["concepts"],
            1
        );
        write(
            cwd,
            "openctx.toml",
            "schema=1\n[[bundles]]\nalias='other'\nroot='knowledge'\n",
        );
        response(cwd, &["check"], 2);
        response(cwd, &["init"], 2);
        assert_eq!(
            ok(cwd, &["get", "local:topic", "--config", config])["body"],
            "Useful"
        );
    }
    let dir = project();
    assert_eq!(ok(dir.path(), &["init"])["changed"], false);
    assert!(!dir.path().join(".openctx/config.toml").exists());

    let d = tempdir().unwrap();
    let cwd = d.path();
    write(
        cwd,
        ".okf/knowledge/a.md",
        "---\ntype: Term\n---\nGlossary.",
    );
    fs::create_dir(cwd.join("knowledge")).unwrap();
    response(cwd, &["init"], 2);
    response(cwd, &["add", "pi"], 2);
    assert!(!cwd.join(".openctx").exists());
    fs::remove_dir(cwd.join("knowledge")).unwrap();
    let created = ok(cwd, &["init"]);
    assert_eq!(created["drafts"], 0);
    assert_eq!(ok(cwd, &["get", "local:a"])["body"], "Glossary.");
    assert!(!cwd.join(".openctx/knowledge").exists());
}

#[cfg(unix)]
#[test]
fn hidden_configuration_cannot_escape_through_a_link() {
    use std::os::unix::fs::symlink;
    let d = tempdir().unwrap();
    let outside = tempdir().unwrap();
    symlink(outside.path(), d.path().join(".openctx")).unwrap();
    for args in [
        &["init"][..],
        &["add", "codex"],
        &["check", "--config", ".openctx/config.toml"],
    ] {
        response(d.path(), args, 3);
    }
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
}

#[test]
fn status_checks_path_without_running_another_executable() {
    let dir = tempdir().unwrap();
    let cwd = dir.path();
    let probe = |path: &Path| {
        let mut command = run(cwd, &["status", "--format", "json"]);
        let result = command.env("PATH", path).assert().success();
        let data: Value = serde_json::from_slice(&result.get_output().stdout).unwrap();
        data["executable_on_path"].clone()
    };
    assert_eq!(probe(cwd), "missing");
    assert_eq!(probe(binary().parent().unwrap()), "same");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        write(cwd, "openctx", "#!/bin/sh\necho unexpected > executed\n");
        fs::set_permissions(cwd.join("openctx"), fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(probe(cwd), "different");
        assert!(!cwd.join("executed").exists());
    }
}

#[test]
fn scoped_init_adds_missing_evidence_and_preserves_every_existing_file() {
    use super::git::{commit, git};
    if std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    let dir = tempdir().unwrap();
    let cwd = dir.path();
    git(cwd, &["init", "-q"]);
    // The global selection is full of decisions unrelated to the requested file.
    for n in 0..15 {
        write(cwd, &format!("docs/adr/{n}.md"), "Unrelated");
    }
    write(
        cwd,
        "tests/test_other.py",
        "def test_something_else(): pass",
    );
    commit(cwd, "initial");
    write(cwd, "src/pay.py", "secret = 'never copy this'");
    write(cwd, "tests/test_pay.py", "def test_keeps_id(): pass");
    commit(cwd, "pair");
    let global = ok(cwd, &["init"]);
    assert_eq!(global["drafts"], 12);
    assert_eq!(global["eligible_rules"], 0);
    assert!(
        global["next_action"]
            .as_str()
            .unwrap()
            .contains(global["collection"]["selected"][0]["id"].as_str().unwrap())
    );
    assert_eq!(
        ok(cwd, &["pack", "--path", "src/pay.py", "--allow-drafts"])["outcome"],
        "empty"
    );
    let preview = ok(
        cwd,
        &[
            "init",
            "--path",
            "./src\\pay.py",
            "--path",
            "src/pay.py",
            "--dry-run",
        ],
    );
    assert_eq!(preview["changed"], false);
    assert_eq!(preview["collection"]["paths"], json!(["src/pay.py"]));
    assert_eq!(preview["collection"]["added"], 2);
    assert_eq!(preview["collection"]["candidates"], 2);
    assert_eq!(
        preview["collection"]["selected"][1]["source"],
        "tests/test_pay.py"
    );
    assert_eq!(ok(cwd, &["status"])["drafts"], 12);
    let args = ["init", "--path", "src/pay.py"];
    let result = ok(&cwd.join("src"), &args);
    assert_eq!(result["changed"], true);
    assert_eq!(result["drafts"], 14);
    assert_eq!(result["files"], preview["files"]);
    assert_eq!(ok(cwd, &args)["changed"], false);
    let ordinary = ["pack", "--path", "src/pay.py"];
    assert_eq!(ok(cwd, &ordinary)["outcome"], "empty");
    let review = ok(cwd, &["pack", "--allow-drafts", "--path", "src/pay.py"]);
    assert_eq!(ids(&review).len(), 2);
    assert!(review.to_string().contains("test_keeps_id"));
    assert!(!review.to_string().contains("never copy this"));

    // Approval is separate and can change the matching file. A later collection
    // must not overwrite it or relabel that older decision as new evidence.
    let id = result["collection"]["selected"][1]["id"].as_str().unwrap();
    rule(
        cwd,
        id.strip_prefix("local:").unwrap(),
        "x-openctx-paths: [src/pay.py]\n",
        "Keep the original event ID.",
    );
    assert!(result["next_action"].as_str().unwrap().contains(id));
    let rerun = ok(cwd, &args);
    assert_eq!(rerun["changed"], false);
    assert_eq!(rerun["eligible_rules"], 1);
    assert_eq!(rerun["drafts"], 13);
    assert_eq!(rerun["collection"]["preserved"][0]["id"], id);
    assert_eq!(ids(&ok(cwd, &ordinary)), [id]);
    assert_eq!(ok(cwd, &["get", id])["body"], "Keep the original event ID.");
    assert!(ok(cwd, &["init"])["collection"].is_null());
}

#[test]
fn scoped_init_checks_paths_and_limits_before_writing() {
    let dir = tempdir().unwrap();
    let cwd = dir.path();
    response(cwd, &["init", "--path", "src/a.rs"], 3);
    response(cwd, &["init", "--empty", "--path", "src/a.rs"], 2);
    response(cwd, &["init", "--path", "../secret"], 2);
    assert!(!cwd.join(".openctx").exists());
    use super::git::{commit, git};
    if std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    git(cwd, &["init", "-q"]);
    write(cwd, "src/a.rs", "fn main() {}");
    write(cwd, "tests/a.rs", "#[test]\nfn retry() {}");
    commit(cwd, "seed");
    write(cwd, "tests/new.rs", "untracked");
    for invalid in ["tests", "tests/new.rs", "*.rs", "absent.rs"] {
        response(cwd, &["init", "--path", "src/a.rs", "--path", invalid], 2);
    }
    assert!(!cwd.join(".openctx").exists());
    let args = ["init", "--root", "rules", "--path", "src/a.rs"];
    let cfg = "schema=1\n[[bundles]]\nalias='team'\nroot='rules'\n";
    write(cwd, "rules/decision.md", "---\ntype: Rule\n---\nOriginal");
    write(cwd, "openctx.toml", cfg);
    response(cwd, &["init", "--path", "src/a.rs"], 2);
    write(
        cwd,
        "openctx.toml",
        &format!("{cfg}[selection]\nallow_drafts=true\n"),
    );
    response(cwd, &args, 2);
    write(
        cwd,
        "openctx.toml",
        &format!("{cfg}[limits]\nmax_files=2\n"),
    );
    assert_eq!(response(cwd, &args, 5)["code"], "LIMIT_EXCEEDED");
    assert!(!cwd.join("rules/review").exists());
    write(cwd, "openctx.toml", cfg);
    let result = ok(cwd, &args);
    assert_eq!(result["collection"]["added"], 2);
    assert_eq!(result["eligible_rules"], 1);
    assert!(
        result["next_action"]
            .as_str()
            .unwrap()
            .contains("get team:review/")
    );
    assert_eq!(contents(cwd, "openctx.toml"), cfg);
    assert_eq!(ok(cwd, &["get", "team:decision"])["body"], "Original");
}

#[test]
fn scoped_init_prioritizes_direct_and_narrow_changes_over_busy_tests() {
    use super::git::{commit, git};
    if std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    let dir = tempdir().unwrap();
    let cwd = dir.path();
    git(cwd, &["init", "-q"]);
    write(cwd, "src/worker.rs", "fn run() {}");
    for n in 0..15 {
        write(
            cwd,
            &format!("tests/common{n}.rs"),
            "#[test]\nfn smoke() {}",
        );
    }
    commit(cwd, "broad change");
    write(cwd, "src/worker.rs", "fn run() { return; }");
    write(cwd, "tests/worker.rs", "#[test]\nfn correct() {}");
    write(cwd, "tests/another.rs", "#[test]\nfn unrelated() {}");
    commit(cwd, "focused change");
    write(cwd, "tests/common0.rs", "#[test]\nfn changed() {}");
    commit(cwd, "unrelated change");
    let created = ok(cwd, &["init", "--path", "src/worker.rs"]);
    let selected = created["collection"]["selected"].as_array().unwrap();
    assert_eq!(selected.len(), 12);
    assert_eq!(selected[0]["source"], "src/worker.rs");
    assert_eq!(selected[1]["source"], "tests/worker.rs");
    let next = ok(cwd, &["init", "--path", "tests/common9.rs"]);
    assert_eq!(
        next["collection"]["selected"][0]["source"],
        "tests/common9.rs"
    );
    assert_eq!(next["collection"]["selected"].as_array().unwrap().len(), 1);
}

#[test]
fn init_rejects_reserved_roots_before_making_a_second_config() {
    let dir = tempdir().unwrap();
    let cwd = dir.path();
    for root in [
        "openctx.toml",
        "openctx.toml/adr",
        ".openctx/config.toml/adr",
    ] {
        response(cwd, &["init", "--root", root, "--dry-run"], 2);
        response(cwd, &["init", "--root", root], 2);
    }
    assert_eq!(fs::read_dir(cwd).unwrap().count(), 0);
}

#[test]
fn local_draft_review_works_with_strict_delivery_and_a_small_budget() {
    use super::git::{commit, git};
    if std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    let dir = tempdir().unwrap();
    let cwd = dir.path();
    git(cwd, &["init", "-q"]);
    write(cwd, "CLAUDE.md", "Never copy this body");
    commit(cwd, "seed");
    ok(cwd, &["init", "--empty"]);
    let path = ".openctx/config.toml";
    write(
        cwd,
        path,
        &format!(
            "{}\n[selection]\nmin_trust='human-reviewed'\nmax_bytes=512\n",
            contents(cwd, path)
        ),
    );
    let setup = ok(cwd, &["init", "--path", "CLAUDE.md"]);
    let id = setup["collection"]["selected"][0]["id"].as_str().unwrap();
    assert!(
        setup["next_action"]
            .as_str()
            .unwrap()
            .contains(&format!("get {id} --original"))
    );
    let audit = ok(cwd, &["get", id, "--original"]);
    assert!(audit["body"].as_str().unwrap().contains("CLAUDE.md"));
    assert!(!audit.to_string().contains("Never copy this body"));
    response(cwd, &["pack", "--allow-drafts", "--require", id], 4);
    response(cwd, &["get", id], 4);
}

#[test]
fn scoped_init_in_a_nested_workspace_cites_the_repo_path_and_ignores_siblings() {
    use super::git::{commit, git};
    if std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    let dir = tempdir().unwrap();
    let repo = dir.path();
    git(repo, &["init", "-q"]);
    let cwd = repo.join("packages/my team");
    write(
        &cwd,
        "openctx.toml",
        "schema=1\n[[bundles]]\nalias='local'\nroot='.openctx/knowledge'\n",
    );
    fs::create_dir_all(cwd.join(".openctx/knowledge")).unwrap();
    write(&cwd, "src/a.py", "def a(): pass");
    write(&cwd, "tests/test_a.py", "def test_inside(): pass");
    write(repo, "tests/test_a.py", "def test_outside(): pass");
    commit(repo, "monorepo");
    let result = ok(&cwd, &["init", "--path", "src/a.py"]);
    let selected = result["collection"]["selected"].as_array().unwrap();
    assert_eq!(selected.len(), 2);
    assert_eq!(selected[1]["source"], "tests/test_a.py");
    let id = selected[1]["id"].as_str().unwrap();
    let draft = contents(
        &cwd,
        &format!(".openctx/knowledge/{}.md", id.trim_start_matches("local:")),
    );
    assert!(draft.contains("/packages/my%20team/tests/test_a.py"));
    assert!(draft.contains("test_inside"));
    assert!(!draft.contains("test_outside"));
    assert!(ids(&ok(&cwd, &["pack", "--path", "src/a.py", "--allow-drafts"])).contains(&id));
}

#[test]
fn scoped_init_cites_the_focused_change_and_skips_cross_module_rewrites() {
    use super::git::{commit, git};
    if std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    let dir = tempdir().unwrap();
    let cwd = dir.path();
    git(cwd, &["init", "-q"]);
    write(cwd, "src/cache.py", "mode = 1");
    write(cwd, "tests/test_cache.py", "def test_mode(): pass");
    commit(cwd, "fix cache permissions");
    let fix = git(cwd, &["rev-parse", "HEAD"]);
    write(cwd, "src/cache.py", "mode = 2");
    write(cwd, "tests/test_cache.py", "def test_mode(): return");
    write(cwd, "notes.txt", "more changes");
    commit(cwd, "later and broader");
    for i in 0..8 {
        write(cwd, &format!("src/module{i}.py"), "formatted = True");
    }
    write(cwd, "src/cache.py", "mode=2");
    write(cwd, "tests/test_cache.py", "def test_mode():return");
    write(cwd, "tests/test_xml.py", "def test_xml():pass");
    commit(cwd, "format many modules");
    let global = tempdir().unwrap();
    git(
        cwd,
        &[
            "worktree",
            "add",
            "--detach",
            global.path().to_str().unwrap(),
            "HEAD",
        ],
    );
    ok(global.path(), &["init"]);
    let packet = ok(
        global.path(),
        &["pack", "--allow-drafts", "--path", "src/cache.py"],
    );
    assert_eq!(ids(&packet).len(), 1);
    assert!(
        packet["items"][0]["text"]
            .as_str()
            .unwrap()
            .contains(fix.trim())
    );
    let created = ok(cwd, &["init", "--path", "src/cache.py"]);
    let selected = created["collection"]["selected"].as_array().unwrap();
    assert_eq!(selected.len(), 2);
    assert_eq!(selected[1]["source"], "tests/test_cache.py");
    let id = selected[1]["id"].as_str().unwrap();
    let review = ok(cwd, &["get", id, "--original"]);
    assert!(review["body"].as_str().unwrap().contains(fix.trim()));
    let explicit = ok(cwd, &["init", "--path", "tests/test_xml.py"]);
    assert_eq!(explicit["collection"]["added"], 1);
}

// Generated with v0.2.0 add claude --no-mcp --no-hooks. Keep the two
// text files immutable so a shallow checkout can exercise a real upgrade.
fn install_020(root: &Path) {
    write(
        root,
        ".openctx/clients.json",
        include_str!("../fixtures/setup-0.2.0/clients.json"),
    );
    write(
        root,
        ".claude/skills/openctx-author/SKILL.md",
        include_str!("../fixtures/setup-0.2.0/author.txt"),
    );
    write(
        root,
        ".claude/skills/openctx-workflow/SKILL.md",
        include_str!("../fixtures/setup-0.2.0/workflow.txt"),
    );
}

#[test]
fn upgrade_owned_skills_previews_updates_and_keeps_the_legacy_bundle() {
    let dir = project();
    let cwd = dir.path();
    install_020(cwd);
    let config = contents(cwd, "openctx.toml");
    rule(cwd, "retry", "", "Never change my knowledge.");
    let receipt = ".openctx/clients.json";
    let author = ".claude/skills/openctx-author/SKILL.md";
    let reader = ".claude/skills/openctx-workflow/SKILL.md";
    let before = [author, reader, receipt].map(|p| contents(cwd, p));
    let args = ["add", "claude", "--no-mcp", "--no-hooks"];
    assert_eq!(
        ok(cwd, &["status"])["clients"]["claude"]["state"],
        "degraded"
    );
    let mut preview = args.to_vec();
    preview.push("--dry-run");
    let plan = ok(cwd, &preview);
    assert_eq!(plan["changed"], false);
    assert_eq!(plan["changes"].as_object().unwrap().len(), 3);
    assert_eq!([author, reader, receipt].map(|p| contents(cwd, p)), before);
    let result = ok(cwd, &args);
    assert_eq!(result["changes"], plan["changes"]);
    assert_eq!(
        result["clients"]["claude"]["capabilities"]["reader"],
        "verified"
    );
    let owned: Value = serde_json::from_slice(&fs::read(cwd.join(receipt)).unwrap()).unwrap();
    for path in [author, reader] {
        assert_eq!(
            owned["owned"][path]["created"],
            result["changes"][path]["after"]
        );
    }
    ok(cwd, &["skill", "check", "--target", "claude"]);
    assert_eq!(ok(cwd, &args)["changed"], false);
    assert_eq!(ok(cwd, &["remove", "claude"])["preserved"], json!([]));
    assert!(!cwd.join(author).exists() && !cwd.join(reader).exists());
    assert_eq!(contents(cwd, "openctx.toml"), config);
    assert!(!cwd.join(".openctx/config.toml").exists());
    assert!(contents(cwd, "knowledge/retry.md").contains("Never change my knowledge."));
}

#[test]
fn upgrade_preserves_edits_and_rejects_unowned_or_forged_skill_receipts() {
    use sha2::{Digest, Sha256};
    let receipt = ".openctx/clients.json";
    let author = ".claude/skills/openctx-author/SKILL.md";
    let reader = ".claude/skills/openctx-workflow/SKILL.md";
    for case in ["edited", "forged", "unowned", "orphan", "wrong_guide"] {
        let dir = project();
        let cwd = dir.path();
        install_020(cwd);
        let mut data: Value =
            serde_json::from_slice(&fs::read(cwd.join(receipt)).unwrap()).unwrap();
        match case {
            "edited" => write(cwd, reader, "my changes"),
            "forged" => {
                write(cwd, reader, "my changes");
                data["owned"][reader]["created"] = json!(hex::encode(Sha256::digest("my changes")));
            }
            "unowned" => {
                data["owned"].as_object_mut().unwrap().remove(reader);
            }
            "orphan" => data["clients"] = json!({}),
            _ => {
                write(cwd, reader, &contents(cwd, author));
                data["owned"][reader] = data["owned"][author].clone();
            }
        }
        write(cwd, receipt, &data.to_string());
        let before = [author, reader, receipt].map(|p| contents(cwd, p));
        response(cwd, &["add", "claude", "--dry-run"], 7);
        response(cwd, &["add", "claude"], 7);
        assert_eq!(
            [author, reader, receipt].map(|p| contents(cwd, p)),
            before,
            "{case}"
        );
        assert!(!cwd.join(".mcp.json").exists());
        ok(cwd, &["remove", "claude"]);
        assert_eq!(contents(cwd, reader), before[1], "{case}");
    }
}

#[test]
fn shared_skills_upgrade_once_and_remain_until_last_client_is_removed() {
    let dir = project();
    let cwd = dir.path();
    // The .agents layout is shared by Codex, pi and OpenCode.
    install_020(cwd);
    fs::rename(cwd.join(".claude"), cwd.join(".agents")).unwrap();
    let receipt = ".openctx/clients.json";
    let data = contents(cwd, receipt)
        .replace(".claude/", ".agents/")
        .replace("\"claude\":", "\"codex\":");
    write(cwd, receipt, &data);
    let add = ["add", "pi", "--no-mcp"];
    assert_eq!(ok(cwd, &add)["changed"], true);
    ok(cwd, &["skill", "check", "--target", "agents"]);
    assert_eq!(ok(cwd, &add)["changed"], false);
    ok(cwd, &["remove", "pi"]);
    ok(cwd, &["skill", "check", "--target", "agents"]);
    ok(cwd, &["remove", "codex"]);
    assert!(!cwd.join(".agents/skills/openctx-author/SKILL.md").exists());
    assert!(
        !cwd.join(".agents/skills/openctx-workflow/SKILL.md")
            .exists()
    );
}
