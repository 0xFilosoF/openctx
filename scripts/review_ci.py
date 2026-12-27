"""Generate private review handoffs in a fresh directory. Print counts only, never post a PR."""

import argparse
from collections import Counter
import json
from pathlib import Path
import subprocess
import sys


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", default="openctx")
    parser.add_argument("--base", required=True)
    parser.add_argument("--head", default="HEAD")
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    args.out.mkdir(mode=0o700, exist_ok=False)
    drift = subprocess.run([args.binary, "drift", "--base", args.base, "--head", args.head,
                            "--format", "json"], stdout=subprocess.PIPE)
    if drift.returncode:
        return drift.returncode
    result = json.loads(drift.stdout)
    (args.out / "drift.json").write_bytes(drift.stdout)
    counts = Counter(row["state"] for row in result["findings"])
    print("### Knowledge review\n")
    for state in ("clean", "review_needed", "unknown", "invalid"):
        print(f"- {state} · {counts[state]}")
    ids = result["gate"]["blocking"]
    print(f"- Unresolved protected rules · {len(ids)}")
    if ids:
        cmd = [args.binary, "propose", "--base", result["code_base"], "--head", result["code_ref"],
               "--expect-snapshot", result["snapshot_id"], "--as-of", result["as_of"],
               "--format", "json"]
        for row in result["findings"]:
            if row["id"] in ids and row["evidence"] is not None:
                cmd.extend(["--rule", row["id"]])
        proposal = subprocess.run(cmd, stdout=subprocess.PIPE)
        if proposal.returncode:
            return proposal.returncode
        (args.out / "proposal.json").write_bytes(proposal.stdout)
        return 5
    return 0


if __name__ == "__main__":
    sys.exit(main())
