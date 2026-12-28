"""Compare complete v1 pack/search output, including exit status, stderr and final newlines."""

import argparse
from collections import Counter
import json
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
AT = "2026-12-01T00:00:00Z"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--legacy", type=Path, required=True, help="0.1.2 binary")
    parser.add_argument("--policies", type=Path, required=True, help="pre-refactor 0.2.0 binary")
    parser.add_argument("--new", type=Path, default=ROOT / "target/debug/openctx")
    args = parser.parse_args()
    checked = Counter()

    def compare(name, cwd, command, request=None):
        data = json.dumps(request).encode() if request else None
        before = args.policies if name == "policy" else args.legacy
        runs = []
        for binary in (before, args.new):
            run = subprocess.run([binary.resolve(), *command], cwd=cwd,
                                 input=data, capture_output=True, timeout=15)
            if run.returncode not in (0, 4, 6):
                raise SystemExit(f"Unexpected exit {run.returncode} in {name}: {run.stderr!r}")
            runs.append((run.returncode, run.stdout, run.stderr))
        if runs[0] != runs[1]:
            raise SystemExit(f"Difference in {name} case {checked[name]+1}: {command} {request}")
        checked[name] += 1
        return run.stdout

    packet = ["pack", "--request", "-"]
    corpus = ROOT / "fixtures/eval"
    for split in ("development", "held-out"):
        for line in (corpus / f"{split}.jsonl").read_text().splitlines():
            case = json.loads(line)
            compare(split, corpus, packet, dict(case["request"], as_of=case["as_of"]))
    # Pre-0.3 binaries need an explicit root to read the new workspace layout.
    golden = compare("golden", ROOT / "examples/delivery",
                     ["pack", "--bundle", ".openctx/knowledge", "--request", "request.v1.json"])
    if golden != (ROOT / "tests/golden/delivery.json").read_bytes():
        raise SystemExit("Golden changed")
    for query in ("!!!", "規則", "Проверка", "ledger:journal", "journal, PAYOUT + tax",
                  "HTTPServer.name v2", "refunds", "reserve", "immutability", "the and for"):
        compare("search", corpus, ["search", query, "--as-of", AT, "--explain", "--format", "json"])
        for limit in (512, 1350, 16384):
            for fmt in ("json", "md"):
                compare("mixed", corpus, packet, dict(schema="request.v1", as_of=AT, task=query,
                        paths=["src/payouts/bank/wire.rs"], required=["ledger:journal"],
                        role="backend", max_bytes=limit, explain=True, format=fmt))
    with tempfile.TemporaryDirectory() as temp:
        dest = Path(temp)
        shutil.copytree(ROOT / "fixtures/policy", dest, dirs_exist_ok=True)
        request = dict(schema="request.v1", as_of=AT, paths=["src/delivery/send.rs"],
                       format="json", explain=True)
        compare("policy", dest, packet, request)
        shutil.copyfile(dest / "reviewed.md", dest / "knowledge/rules/retry.md")
        for extra in ({}, dict(required=["local:rules/retry"]), dict(max_bytes=512),
                      dict(expect_snapshot="0" * 64), dict(required=["local:missing"])):
            compare("policy", dest, packet, dict(request, **extra))
    print(sum(checked.values()), "byte-identical comparisons", dict(checked))


if __name__ == "__main__":
    main()
