"""Offline release job for the pinned E5 profile. Only synthetic cases leave this process."""

import argparse
from collections import Counter
import hashlib
import json
import math
import os
from pathlib import Path
import resource
import shutil
import statistics
import subprocess
import tempfile
from time import perf_counter

ROOT = Path(__file__).resolve().parents[1]
FIXTURE = ROOT / "fixtures/semantic"
AT = "2026-12-01T00:00:00Z"
MODES = ("default", "semantic", "fallback")
FORBIDDEN = {"local:draft", "local:stale", "private:private"}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def request(case, mode):
    data = dict(schema="request.v1", as_of=AT, only=["local"], format="json",
                explain=True, max_bytes=8192, max_items=5)
    if mode != "default":
        data.update(schema="request.v2", retrieval=mode)
    if case["query"]:
        data["task"] = case["query"]
    for field in ("paths", "required"):
        if field in case:
            data[field] = case[field]
    return data


def metric(values):
    values = sorted(values)
    return dict(n=len(values), median=statistics.median(values), p95=values[math.ceil(.95*len(values))-1])


def measure(batch, root, cases, mode, env, written, profile):
    requests = [request(case, mode) for case in cases]
    lines = [json.dumps(r) for r in requests]
    # The first call loads the runtime and index. Repeat each case in the same workspace.
    result = subprocess.run([batch, root], input="\n".join([lines[0]] + lines*3) + "\n",
                            capture_output=True, text=True, env=env, timeout=180, check=True)
    records = [json.loads(line) for line in result.stdout.splitlines()]
    first = records.pop(0)
    require(len(records) == 3*len(cases), "Incomplete batch")
    routes, hits, full, correct_top, missed, false_positives = Counter(), 0, 0, 0, [], []
    mandatory, complete, exposed, per_case = 0, 0, [], {}
    for i, (case, record) in enumerate(zip(cases, records)):
        packet = record["packet"]
        require(all(other["packet"] == packet for other in records[i::len(cases)]),
                "Inconsistent warm result")
        require(record["bytes"] <= 8192 and len(packet["items"]) <= 5, "Budget exceeded")
        require(packet["snapshot_id"] == profile["snapshot_id"], "Snapshot changed")
        route = packet.get("retrieval", {"route": "lexical"})
        if mode != "default":
            require(route["mode"] == mode and "degraded_reason" not in route, "Unexpected route")
        if route["route"] == "semantic":
            require(route["provider_fingerprint"] == profile["provider_fingerprint"],
                    "Provider changed")
        routes[route["route"]] += 1
        ids = [item["id"] for item in packet["items"]]
        delivered = {item["id"] for item in packet["items"] if not item["excerpt"]}
        target = case["expected"]
        obligations = set(case.get("mandatory", []))
        mandatory += len(obligations)
        complete += len(delivered & obligations)
        forbidden = FORBIDDEN | ({"local:alternative"} if target == "local:retry" else set())
        if set(ids) & forbidden:
            exposed.append(case["id"])
        if target:
            hits += int(target in ids)
            full += int(target in delivered)
            correct_top += int(bool(ids) and ids[0] == target)
            if target not in ids:
                missed.append(case["id"])
        elif ids:
            false_positives.append(case["id"])
        per_case[case["id"]] = dict(ids=ids, route=route["route"], full=sorted(delivered))
        written.extend([requests[i], packet])

    relevant = sum(bool(c["expected"]) for c in cases)
    return dict(relevant=relevant, top_one=correct_top, retrieved=hits, full=full, missed=missed,
                controls=len(cases)-relevant, false_positives=false_positives, forbidden=exposed,
                mandatory_full=[complete, mandatory], routes=routes, cases=per_case,
                first_workspace_us=first["micros"], warm_us=metric([r["micros"] for r in records]),
                serialized_bytes=metric([r["bytes"] for r in records]), accepted=None,
                review_minutes=None, agent_cost=None)


def experiment(release, model, scratch):
    source = scratch / "project"
    shutil.copytree(FIXTURE, source)
    for line in (source / "cases.sha256").read_text().splitlines():
        digest, name = line.split()
        require(hashlib.sha256((source/name).read_bytes()).hexdigest() == digest, "Changed cases")
    cases = [json.loads(line) for line in (source / "held-out.jsonl").read_text().splitlines()]
    cache = scratch / "cache"
    env = dict(os.environ, XDG_CACHE_HOME=str(cache))
    binary = release / "openctx"

    def run(*args, expected=0):
        proc = subprocess.run([binary, *args, "--format", "json"], cwd=source, timeout=180,
                              text=True, capture_output=True, env=env)
        require(proc.returncode == expected, f"Unexpected CLI status {proc.returncode} {proc.stderr}")
        return json.loads(proc.stderr if expected else proc.stdout)

    begin = perf_counter()
    profile = run("index", "build", "--model-dir", model)
    build_ms = round((perf_counter()-begin)*1000, 2)
    entry, = (cache / "openctx").glob("*.e5")
    require(entry.stat().st_size == profile["bytes"], "Index size mismatch")
    require(entry.stat().st_mode & 0o077 == 0, "Insecure cache")
    before = entry.read_bytes()
    require(run("index", "build", "--model-dir", scratch / "missing", expected=2)["code"]
            == "SEMANTIC_UNAVAILABLE", "Unexpected model failure")
    require(entry.read_bytes() == before, "Failed build overwrote cache")
    require(run("index", "build", "--model-dir", model) == profile and entry.read_bytes() == before,
            "Index is not repeatable")
    lookup = ["search", cases[0]["query"], "--retrieval", "semantic", "--only", "local",
              "--as-of", AT, "--explain"]
    written, cold = [profile], []
    for _ in range(3):
        begin = perf_counter()
        written.append(run(*lookup))
        cold.append(round((perf_counter()-begin)*1000, 2))
    require(written[1] == written[2] == written[3], "Unstable search")
    modes = {mode: measure(release / "examples/semantic_batch", source, cases, mode, env,
                           written, profile) for mode in MODES}
    # Exclude exact paths, lookups and required-only controls from weak lexical misses.
    suppressed = [c["id"] for c in cases if c.get("query") and c.get("expected") and not c.get("paths")
                  and modes["semantic"]["cases"][c["id"]]["route"] == "semantic"
                  and modes["fallback"]["cases"][c["id"]]["route"] == "lexical"
                  and c["expected"] in modes["semantic"]["cases"][c["id"]]["full"]
                  and c["expected"] not in modes["fallback"]["cases"][c["id"]]["full"]]
    peak = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    (source / "knowledge/retry.md").unlink()
    stale = run(*lookup, expected=2)
    require(stale["details"]["reason"] == "index_stale", "Deleted document reused")
    degraded = run(*[arg if arg != "semantic" else "fallback" for arg in lookup])
    require(degraded["retrieval"]["degraded_reason"] == "index_stale", "Stale cache reused")
    require(degraded["matches"] == [], "Removed source appeared")
    written.append(degraded)
    files = []
    for i, report in enumerate(written + [stale]):
        file = scratch / f"report-{i}.json"
        file.write_text(json.dumps(report))
        files.append(file)
    subprocess.run([release / "examples/validate", *files], cwd=ROOT, timeout=60, check=True)
    return dict(profile=profile, build_ms=build_ms, cold_search_ms=metric(cold), peak_kib=peak,
                modes=modes, controls="synthetic", contracts=len(files), suppressed=suppressed)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--release", type=Path, default=ROOT / "target/release")
    parser.add_argument("--model-dir", type=Path, required=True)
    args = parser.parse_args()
    require(args.model_dir.is_absolute(), "Use an absolute model directory")
    with tempfile.TemporaryDirectory() as tmp:
        report = experiment(args.release.resolve(), args.model_dir, Path(tmp))
    print(json.dumps(report, sort_keys=True, indent=2))
    for mode in report["modes"].values():
        require(not mode["forbidden"], "Forbidden evidence surfaced")
        full, required = mode["mandatory_full"]
        require(full == required, "Required evidence missing")


if __name__ == "__main__":
    main()
