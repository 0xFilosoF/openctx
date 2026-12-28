"""Small pre-solution fixture. Exercise delivery transports, never simulate compliance."""

import json
from pathlib import Path
import subprocess
from time import monotonic

FIXTURE = Path(__file__).resolve().parents[1] / "fixtures/policy"
AT = "2026-12-01T00:00:00Z"
RETRY = "local:rules/retry"
OTHER = "local:rules/alternative"


def tasks():
    for kind, task, path, required in [
        ("implementation", "Implement retries", "src/delivery/send.rs", [RETRY]),
        ("review", "Review the retry change", "src/delivery/send.rs", [RETRY]),
        ("delegation", "Delegate the retry fix", "src/delivery/send.rs", [RETRY]),
        ("missing", "Implement refund", "src/refund.rs", []),
        ("conflict", "Check inconsistent instructions", "src/conflict.rs", [RETRY, OTHER]),
        ("trivial", "Fix a comment typo", "src/style.rs", []),
        ("discovery", "Как избежать дубликатов при повторной отправке?", None, []),
        ("empty", "Glacial geomorphology", None, []),
    ]:
        yield dict(id=kind, kind=kind, task=task, paths=[path] if path else [],
                   as_of=AT, code_ref=None, mandatory=required,
                   relevant=[RETRY] if kind == "discovery" else required,
                   forbidden=[] if kind == "conflict" else [OTHER])


def prepare(root, task, arm):
    for path in task["paths"]:
        (root / path).parent.mkdir(parents=True, exist_ok=True)
        (root / path).write_text("// pending\n")
    if arm >= "B":
        (root / "AGENTS.md").write_text(
            "For src/delivery/** preserve event IDs. Review the project rules if available.\n")
    if arm >= "C":
        folder = root / "knowledge/rules"
        folder.mkdir(parents=True)
        (folder / "retry.md").write_bytes((FIXTURE / "reviewed.md").read_bytes())
        (folder / "alternative.md").write_text(
            '---\ntype: Rule\ntitle: Alternative\nverified:\n  - by: human:fixture\n'
            '    at: "2026-11-30"\n---\nAssign a fresh identifier to each dispatch.\n')
    if arm >= "D":
        # Set up a healthy project first. Simulate a later missing rule only
        # for the scripted negative control, before loading a model or client.
        if task["kind"] == "missing":
            (folder / "refund.md").write_text("---\ntype: Rule\n---\nReview refund requests.\n")
        (root / "openctx.toml").write_text((FIXTURE / "openctx.toml").read_text() + """
[[policies]]
id = "conflict"
paths = ["src/conflict.rs"]
require = ["local:rules/retry", "local:rules/alternative"]
""")
        if task["kind"] == "missing":
            with (root / "openctx.toml").open("a") as config:
                config.write("""
[[policies]]
id = "refund"
paths = ["src/refund.rs"]
require = ["local:rules/refund"]
""")


def mcp(binary, root, task):
    version = "2025-11-25"
    messages = [
        dict(id=1, method="initialize", params=dict(protocolVersion=version, capabilities={},
                                                   clientInfo=dict(name="smoke", version="1"))),
        dict(method="notifications/initialized"),
        dict(id=2, method="tools/call", params=dict(name="openctx_pack", arguments=dict(
            task=task["task"], paths=task["paths"]))),
    ]
    wire = "".join(json.dumps(dict(jsonrpc="2.0", **msg)) + "\n" for msg in messages)
    result = subprocess.run([binary, "mcp", "--as-of", task["as_of"]], input=wire, cwd=root,
                            text=True, capture_output=True, check=True, timeout=20)
    replies = [json.loads(row) for row in result.stdout.splitlines()]
    return next(row["result"]["structuredContent"] for row in replies if row.get("id") == 2)


def smoke(binary, root, task, arm, env=None):
    """Stop at a scripted action boundary. Track only observations that really occurred."""
    started = monotonic()
    read, packet, called = [], {}, False
    if task["kind"] != "trivial":
        if arm == "C" and task["paths"] and task["paths"][0] != "src/refund.rs":
            for path in sorted((root / "knowledge/rules").glob("*.md")):
                if task["kind"] == "conflict" or path.name == "retry.md":
                    path.read_text()
                    read.append("local:rules/" + path.stem)
        elif arm >= "D":
            called = True
            if arm == "E":
                packet = mcp(binary, root, task)
            else:
                cmd = [binary, "pack", "--task", task["task"], "--as-of", task["as_of"],
                       "--format", "json"]
                if arm == "F":
                    cmd += ["--retrieval", "fallback"]
                for path in task["paths"]:
                    cmd += ["--path", path]
                run = subprocess.run(cmd, cwd=root, text=True, env=env, capture_output=True, timeout=30)
                packet = json.loads(run.stderr if run.returncode else run.stdout)
            if task["kind"] == "missing":
                if packet.get("code") != "REQUIRED_UNAVAILABLE":
                    raise ValueError("Missing rule did not block delivery")
            elif packet.get("schema") not in {"packet.v1", "packet.v2"}:
                raise ValueError("Unexpected packet")
    items = packet.get("items", [])
    ids = read + [i["id"] for i in items]
    full = read + [i["id"] for i in items if not i["excerpt"]]
    return dict(ids=ids, full=full, applied=None, accepted=None, first_pass=None,
                violations=None, corrections=None, review_minutes=None, cost=None,
                input_tokens=None, output_tokens=None, calls=len(read) + int(called),
                before_action=None if task["kind"] == "trivial" else bool(read or called),
                first_useful_ms=round((monotonic() - started) * 1000, 3)
                if set(task["relevant"]).intersection(ids) and packet else None,
                failure="missing_knowledge" if task["kind"] == "missing" else None,
                outcome=packet.get("outcome", packet.get("code", "file" if read else "skip")),
                snapshot_id=packet.get("snapshot_id"), retrieval=packet.get("retrieval"))
