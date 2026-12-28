"""Check the delivery contract in a temporary project with synthetic review records."""

import argparse
import json
from pathlib import Path
import subprocess
import tempfile

CLOCK = "2026-12-01T00:00:00Z"
TASK = "Reduce latency"
PATH = "src/delivery/send.rs"
RULES = {
    "retry": "Reuse the original event ID on every attempt.",
    "identity": "Persist the event ID before the first send.",
}
POLICY = """
[[policies]]
id = "delivery"
paths = ["src/delivery/**"]
require = ["local:rules/retry"]
min_trust = "human-reviewed"
"""


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def prove(binary, root):
    def run(*args, expected=0):
        proc = subprocess.run(
            [binary, *args, "--format", "json"], cwd=root, capture_output=True, timeout=30
        )
        require(proc.returncode == expected, f"{args}: expected {expected}, got {proc}")
        if expected:
            require(not proc.stdout, f"{args}: unexpected partial output")
            return json.loads(proc.stderr)
        return json.loads(proc.stdout)

    run("init", "--empty")
    config = root / ".openctx/config.toml"
    with config.open("a", encoding="utf-8") as file:
        file.write(POLICY)
    rules = root / ".openctx/knowledge/rules"
    rules.mkdir(exist_ok=True)
    for name, text in RULES.items():
        dependency = "x-openctx-requires: [/rules/identity.md]\n" if name == "retry" else ""
        (rules / f"{name}.md").write_text(
            f"---\ntype: Rule\ntitle: {name.title()}\nstatus: stable\n{dependency}"
            "verified: [{by: 'human:fixture', at: '2026-11-30'}]\n"
            f"---\n{text}\n", encoding="utf-8"
        )

    check = ("check", "--strict", "--as-of", CLOCK)
    run(*check)
    query = ("pack", "--task", TASK, "--as-of", CLOCK, "--explain")
    request = (*query, "--path", PATH)
    control = run(*query)
    require(control["outcome"] == "empty", "Task-only control returned evidence")
    packet = run(*request)
    snapshot = packet["snapshot_id"]
    require(run(*request, "--expect-snapshot", snapshot) == packet, "Replay changed")
    items = {item["id"]: item for item in packet["items"]}
    require(set(items) == {"local:rules/" + name for name in RULES}, "Wrong IDs")
    for name, text in RULES.items():
        item = items["local:rules/" + name]
        require(item["required"] and not item["excerpt"] and item["text"] == text, name)
        require(item["trust"] == "human-reviewed" and item["lines"] and item["sha256"], name)
    require(packet["requirements"]["matches"] == {"delivery": [PATH]}, "Wrong scope")

    failures = {}

    def reject(label, args, expected, code=None):
        error = run(*args, expected=expected)
        if code:
            require(error["code"] == code, f"{label}: {error}")
        failures[label] = {"exit": expected, "code": error["code"]}

    reject("one_item", (*request, "--max-items", "1"), 4, "BUDGET_TOO_SMALL")
    reject("small_budget", (*request, "--max-bytes", "512"), 4, "BUDGET_TOO_SMALL")
    dep = rules / "identity.md"
    original = dep.read_text(encoding="utf-8")
    dep.unlink()
    reject("missing", request, 4, "REQUIRED_UNAVAILABLE")
    reject("strict_missing", check, 5, "CHECK_FAILED")
    for label, change in (
        ("draft", "status: draft"),
        ("expired", "status: stable\nstale_after: '2026-11-30'"),
    ):
        dep.write_text(original.replace("status: stable", change), encoding="utf-8")
        reject(label, request, 4, "REQUIRED_UNAVAILABLE")
    dep.write_text(original.replace("human:fixture", "build"), encoding="utf-8")
    reject("below_trust_floor", request, 4, "REQUIRED_UNAVAILABLE")
    dep.write_text(original + "Record the acknowledgement.\n", encoding="utf-8")
    reject("changed_snapshot", (*request, "--expect-snapshot", snapshot), 6, "SNAPSHOT_MISMATCH")

    return {
        "task_only": control["outcome"], "path": PATH, "snapshot_id": snapshot,
        "origins": packet["requirements"]["origins"],
        "complete_required": sorted(items), "replay_equal": True, "refusals": failures,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True, type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as temp:
        print(json.dumps(prove(args.binary.resolve(strict=True), Path(temp)), indent=2))
