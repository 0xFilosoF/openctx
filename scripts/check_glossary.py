"""Test required delivery of a glossary and two ADRs without editing the example."""

import argparse
import json
from pathlib import Path
import shutil
import subprocess
import tempfile

EXAMPLE = Path(__file__).resolve().parents[1] / "examples/glossary"
CLOCK = "2026-12-01T00:00:00Z"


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

    def pack(*args, expected=0):
        return run("pack", "--path", "src/outbound/send.py", "--expect-policy", "outbound",
                   "--explain", *args, expected=expected)

    def required(packet):
        return sorted(i["id"] for i in packet["items"] if i["required"] and not i["excerpt"])

    shutil.copytree(EXAMPLE, workspace)
    glossary = workspace / ".openctx/knowledge/GLOSSARY.md"
    retry = workspace / ".openctx/knowledge/adr/retry.md"
    terms = glossary.read_text(encoding="utf-8")
    decision = retry.read_text(encoding="utf-8")
    result = {}
    # Leave the Markdown link in place. Optional ranking can change independently.
    retry.write_text(decision.replace('"/GLOSSARY.md", ', ''), encoding="utf-8")
    glossary.write_text(terms.split("---\n", 2)[2], encoding="utf-8")
    result["plain_link"] = required(pack())
    glossary.write_text(terms, encoding="utf-8")
    result["typed_link"] = required(pack())
    decisions = ["local:adr/identity", "local:adr/retry"]
    verify(result["plain_link"] == result["typed_link"] == decisions, "Unexpected requirement")

    retry.write_text(decision, encoding="utf-8")
    run("check", "--strict")
    packet = pack()
    result["explicit_dependency"] = required(packet)
    verify(result["explicit_dependency"] == ["local:GLOSSARY", *decisions], "Missing document")
    body = next(i["text"] for i in packet["items"] if i["id"] == "local:GLOSSARY")
    verify(body == terms.split("---\n", 2)[2].strip(), "Glossary must be delivered in full")

    glossary.unlink()
    result["missing"] = pack(expected=4)["code"]
    glossary.write_text(terms.replace("status: stable", "status: draft"), encoding="utf-8")
    result["draft"] = pack(expected=4)["code"]
    verify(result["missing"] == result["draft"] == "REQUIRED_UNAVAILABLE", "Wrong refusal")

    # A reviewed snapshot can detect an edit even when the file remains valid OKF.
    glossary.write_text(terms.replace("retains its", "must use a different"), encoding="utf-8")
    result["changed"] = pack("--expect-snapshot", packet["snapshot_id"], expected=6)["code"]
    verify(result["changed"] == "SNAPSHOT_MISMATCH", "Undetected glossary edit")
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as temp:
        print(json.dumps(check(args.binary.resolve(strict=True), Path(temp) / "project"), indent=2))
