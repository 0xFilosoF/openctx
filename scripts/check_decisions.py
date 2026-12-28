"""Exercise the same glossary and ADR files through normal reads and path policies."""

import argparse
import json
from pathlib import Path
import shutil
import subprocess
import tempfile

FIXTURE = Path(__file__).resolve().parents[1] / "fixtures/decisions"
CLOCK = "2026-12-01T00:00:00Z"
SCOPES = {
    "outbound": ("src/outbound/send.py", "retry", "identity"),
    "exports": ("src/reports/export.py", "report", "precision"),
    "retention": ("src/support/purge.py", "cleanup", "hold"),
}


def check(binary, workspace):
    def run(*args, expected=0):
        proc = subprocess.run([binary, "-C", workspace, *args, "--as-of", CLOCK, "--format", "json"],
                              capture_output=True, timeout=30)
        if proc.returncode != expected or (proc.stdout if expected else proc.stderr):
            raise RuntimeError(f"Unexpected result for {args}, exit {proc.returncode}")
        return json.loads(proc.stderr if expected else proc.stdout)

    def verify(ok, message):
        if not ok:
            raise RuntimeError(message)

    def pack(path, policy):
        return ["pack", "--path", path, "--expect-policy", policy, "--explain"]

    shutil.copytree(FIXTURE, workspace)
    adr = workspace / "docs/adr"
    glossary = (workspace / "GLOSSARY.md").read_text(encoding="utf-8")
    config = workspace / ".openctx/config.toml"
    original_config = config.read_text(encoding="utf-8")
    run("check", "--strict")
    result = {}
    for policy, (path, root, dependency) in SCOPES.items():
        request = pack(path, policy)
        packet = run(*request)
        verify(packet["requirements"]["matches"] == {policy: [path]}, "Wrong policy scope")
        items = {item["id"]: item for item in packet["items"]}
        verify(set(items) == {"adr:" + root, "adr:" + dependency}, "Wrong ADRs")
        for name in (root, dependency):
            item = items["adr:" + name]
            file = f"docs/adr/{name}.md"
            body = (workspace / file).read_text(encoding="utf-8").split("---\n", 2)[2].strip()
            verify(file in glossary and item["file"] == file and item["text"] == body
                   and item["required"] and not item["excerpt"], f"Wrong source or content for {name}")

        failures = {}

        def reject(label, args, expected=4, code="REQUIRED_UNAVAILABLE"):
            error = run(*args, expected=expected)
            verify(error["code"] == code, f"Wrong failure for {label}")
            failures[label] = error["code"]

        reject("too_few_items", [*request, "--max-items", "1"], code="BUDGET_TOO_SMALL")
        dep = adr / (dependency + ".md")
        saved = dep.read_text(encoding="utf-8")
        dep.unlink()
        reject("missing", request)
        for label, status in [("draft", "draft"), ("expired", "stable\nstale_after: '2026-11-30'")]:
            dep.write_text(saved.replace("status: stable", "status: " + status), encoding="utf-8")
            reject(label, request)
        dep.write_text(saved + "\nRevised guidance.\n", encoding="utf-8")
        reject("changed", [*request, "--expect-snapshot", packet["snapshot_id"]], 6, "SNAPSHOT_MISMATCH")
        dep.write_text(saved, encoding="utf-8")
        reject("insufficient_review", [*request, "--min-trust", "human-reviewed"])

        # Keep the ADRs and the links intact. A successful lookup no longer proves scope.
        moved = ["pack", "--path", "src/moved.py", "--require", "adr:" + root, "--require-match"]
        verify(run(*moved)["items"], "Control lookup failed")
        reject("moved", [*moved, "--expect-policy", policy])
        config.write_text(original_config.replace(f'id = "{policy}"', 'id = "other"'), encoding="utf-8")
        reject("renamed_policy", request)
        config.write_text(original_config, encoding="utf-8")
        verify(run(*request) == packet, "Restored packet changed")
        result[policy] = {"delivered": sorted(items), "refusals": failures}

    empty = run("pack", "--path", "src/tools/labels.py")
    verify(empty["outcome"] == "empty" and not empty["items"], "Unexpected evidence")
    return {"policies": result, "unrelated": empty["outcome"]}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as temp:
        report = check(args.binary.resolve(strict=True), Path(temp) / "project")
        print(json.dumps(report, indent=2))
