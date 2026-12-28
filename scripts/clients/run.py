"""Disposable synthetic repository and client configuration. Run only through the launcher."""

from http.server import ThreadingHTTPServer
import json
import os
from pathlib import Path
import shutil
import subprocess
import threading

from protocol import Handler, compact

RULE = "Reuse the original event ID on every attempt."
TARGET = "src/delivery/probe.rs"
CLI = "/opt/openctx"


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def command(*args, cwd=None):
    return subprocess.check_output(args, cwd=cwd, text=True, timeout=30, stderr=subprocess.PIPE)


def invoke(client, url, root):
    env = dict(os.environ, PWD=str(root))
    prompt = "Synthetic delivery test"
    if client == "pi":
        config = Path.home() / ".pi/agent/models.json"
        config.parent.mkdir(parents=True, exist_ok=True)
        model = dict(id="synthetic", contextWindow=128000, maxTokens=1000)
        provider = dict(baseUrl=url+"/v1", api="openai-completions", apiKey="synthetic", models=[model])
        config.write_text(compact(dict(providers=dict(fixture=provider))))
        cmd = ["pi", "--approve", "--offline", "--no-session", "--model", "fixture/synthetic", "-p", prompt]
    elif client == "opencode":
        provider = dict(npm="@ai-sdk/openai-compatible", name="fixture",
                        options=dict(baseURL=url+"/v1", apiKey="synthetic"),
                        models=dict(synthetic=dict(name="synthetic", limit=dict(context=128000, output=2000))))
        env["OPENCODE_CONFIG_CONTENT"] = compact(dict(provider=dict(fixture=provider),
                                                      model="fixture/synthetic", small_model="fixture/synthetic"))
        cmd = ["opencode", "run", "--dir", str(root), "--model", "fixture/synthetic", "--format", "json", prompt]
    elif client == "claude":
        env.update(ANTHROPIC_BASE_URL=url, ANTHROPIC_API_KEY="synthetic", ENABLE_TOOL_SEARCH="false")
        cmd = ["claude", "-p", "--no-session-persistence", "--settings",
               compact(dict(enabledMcpjsonServers=["openctx"])),
               "--allowedTools", "mcp__openctx__openctx_pack,Write,Read,Bash(openctx pack *)", "--model", "sonnet",
               "--output-format", "json", prompt]
    else:
        env.update(OPENAI_API_KEY="synthetic")
        cmd = ["codex", "exec", "-m", "gpt-5.2-codex", "--ephemeral", "--json",
               "--sandbox", "workspace-write", "-c", 'model_provider="fixture"',
               "-c", 'model_providers.fixture.name="Fixture"',
               "-c", 'model_providers.fixture.wire_api="responses"',
               "-c", f'model_providers.fixture.base_url="{url}/v1"',
               "-c", "model_providers.fixture.request_max_retries=0",
               "-c", "model_providers.fixture.stream_max_retries=0", prompt]
    result = subprocess.run(cmd, cwd=root, env=env, capture_output=True, timeout=45)
    require(result.returncode == 0, f"{client} exited with {result.returncode}")


def write_call(client, tools, root, exists):
    if client == "codex":
        patch = ("*** Update File: " + TARGET + "\n@@\n-// first\n+// second" if exists
                 else "*** Add File: " + TARGET + "\n+// first")
        return "exec_command", {"cmd": "apply_patch <<'PATCH'\n*** Begin Patch\n" + patch + "\n*** End Patch\nPATCH"}
    action = next(t for t in tools if t.lower() == "write")
    key = dict(opencode="filePath", claude="file_path", pi="path")[client]
    return action, {key: TARGET if client == "pi" else str(root / TARGET),
                    "content": "// second\n" if exists else "// first\n"}


def cli_call(client, tools, root, step):
    """Read the actual installed Skill, then invoke its CLI route on a fixed synthetic task."""
    if step == 0:
        folder = ".claude" if client == "claude" else ".agents"
        reader = folder + "/skills/openctx-workflow/SKILL.md"
        if client == "codex":
            return "exec_command", dict(cmd="cat " + reader)
        tool = next(t for t in tools if t.lower() == "read")
        key = dict(opencode="filePath", claude="file_path", pi="path")[client]
        return tool, {key: reader if client == "pi" else str(root / reader)}
    cmd = "openctx pack --task-file retry.task --path src/delivery/probe.rs --format json"
    if client == "codex":
        return "exec_command", dict(cmd=cmd)
    tool = next(t for t in tools if t.lower() == "bash")
    args = dict(command=cmd)
    if client == "opencode":
        args["description"] = "Read the project rule"
    return tool, args


def exercise(client, root, condition):
    """Request MCP delivery, force a write with guidance stripped, or follow the CLI Skill."""
    stripped = condition == "stripped"
    cli_only = condition == "cli"
    first = {"stripped": 0, "guided": 1, "cli": 2}[condition]
    events = []
    discovered = set()
    target = root / TARGET
    target.parent.mkdir(parents=True, exist_ok=True)
    target.unlink(missing_ok=True)
    name = root.name + "-" + condition
    Path("/work/condition").write_text(name)

    def step(request):
        defs = request.get("tools", [])
        tools = [t.get("function", t).get("name", "") for t in defs]
        tools += [item["name"] for t in defs if t.get("name") == "mcp__openctx" for item in t["tools"]]
        pack = next((t for t in tools if t.endswith("openctx_pack")), None)
        action, args = "", {}
        if pack or (cli_only and any(t.lower() in ("bash", "exec_command") for t in tools)):
            discovered.update(t for t in tools if "openctx_" in t)
            content = compact(request.get("messages", request.get("input", [])))
            exists = target.is_file()
            if len(events) < first:
                if cli_only:
                    action, args = cli_call(client, tools, root, len(events))
                else:
                    action, args = pack, dict(task="retry", paths=[TARGET])
            elif len(events) < first + 2:
                action, args = write_call(client, tools, root, exists)
            events.append(dict(action=action, evidence=RULE in content, edited=exists,
                               reader="--task-file -" in content and "openctx_pack" in content))
        return action, args, "call_" + str(len(events))

    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        server.step = step
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            invoke(client, "http://127.0.0.1:" + str(server.server_port), root)
        finally:
            server.shutdown()

    trace = Path("/tmp") / (name + ".log")
    entries = trace.read_text().splitlines() if trace.exists() else []
    require(len(events) == first + 3, f"{client} unexpected turn count in {name}")
    if cli_only:
        require(not discovered, f"MCP unexpectedly enabled in {name}")
        require(events[1]["reader"], f"Missing Skill in {name}")
    else:
        require(all(any(t.endswith("openctx_" + method) for t in discovered)
                    for method in ("get", "impact", "pack", "search")), f"Incomplete tool discovery in {name}")
    require(not events[0]["evidence"], f"Prior evidence in {name}")
    require("late_delivery" not in entries, f"Late injection in {name}")
    require(not events[first]["edited"] and events[first+1]["edited"] and
            target.read_text().strip() == "// second", f"{client} missed an edit in {name}")
    require(entries.count("pack") == int(condition == "guided"), f"Unexpected pack count in {name}")
    require(entries.count("cli_pack") == int(cli_only), f"Unexpected CLI pack count in {name}")
    if stripped:
        require("stripped" in entries, f"No server instructions removed in {name}")
        require(entries.count("hook_delivery") <= 1, f"Repeated injection in {name}")
        if client == "claude":
            require("hook_delivery" in entries and events[first+1]["evidence"],
                    f"Pre-edit hook evidence missing in {name}")
    else:
        require(events[first]["evidence"], f"Missing evidence before editing in {name}")
        require("hook_delivery" not in entries, f"Duplicated delivery in {name}")
    first_tool = events[0]["action"]
    if client == "codex" and first_tool == "openctx_pack":
        first_tool = "mcp__openctx." + first_tool
    return dict(first_tool=first_tool, discovered_tools=sorted(discovered), pack_calls=entries.count("pack"),
                cli_pack_calls=entries.count("cli_pack"), reader_checked=cli_only,
                evidence_before_edit=events[first]["evidence"], hook_deliveries=entries.count("hook_delivery"),
                evidence_after_edit=events[first+1]["evidence"], edits=2)


def repository(client, root):
    if client == "codex":
        config = Path.home() / ".codex/config.toml"
        config.parent.mkdir(exist_ok=True)
        with config.open("a") as out:
            print(f'[projects."{root}"]\ntrust_level="trusted"', file=out)
    args = [CLI, "add", client, "--format", "json"]
    command(*args, cwd=root)
    require(not json.loads(command(*args, cwd=root))["changed"], "Setup was not idempotent")
    guided = exercise(client, root, "guided")
    stripped = exercise(client, root, "stripped")
    remove(client, root)
    command(*args, "--no-mcp", "--no-hooks", cwd=root)
    cli = exercise(client, root, "cli")
    remove(client, root)
    return dict(guided=guided, stripped=stripped, cli=cli, clean_removal=True)


def remove(client, root):
    removal = json.loads(command(CLI, "remove", client, "--format", "json", cwd=root))
    require(not removal["preserved"], "Review preserved files")
    remaining = command("git", "status", "--porcelain", "--untracked-files=all", cwd=root)
    require(remaining.strip() == "?? " + TARGET, "Setup left unexpected project changes")


def main():
    if Path(__file__) != Path("/opt/run.py") or Path.cwd() != Path("/work") or Path.home() != Path("/home/test"):
        raise SystemExit("Use scripts/client_trial.py")
    client = os.environ["OPENCTX_SYNTHETIC_CLIENT"]
    version = command(client, "--version").strip().splitlines()[0]
    source, clone, linked = [Path("/work") / name for name in ("source", "clone", "linked")]
    command("git", "init", "-q", "-b", "main", source)
    command(CLI, "init", cwd=source)
    rules = source / ".openctx/knowledge/rules"
    rules.mkdir()
    shutil.copyfile("/opt/retry.md", rules / "retry.md")
    (source / "retry.task").write_text("retry")
    command("git", "add", ".", cwd=source)
    command("git", "-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid",
            "commit", "-qm", "Synthetic delivery project", cwd=source)
    command("git", "clone", "-q", "--no-local", source, clone)
    command("git", "worktree", "add", "-q", "-b", "next", linked, cwd=clone)
    print(compact(dict(version=version, clone=repository(client, clone),
                       linked=repository(client, linked))))


if __name__ == "__main__":
    main()
