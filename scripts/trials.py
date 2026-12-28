"""Run a randomized delivery smoke test or an authorized, private replay. See docs/trials.md."""

import argparse
from collections import Counter
import hashlib
import json
import math
import os
from pathlib import Path, PurePosixPath
import random
import re
import subprocess
import tempfile
from time import monotonic

import trial_smoke

ROOT = Path(__file__).resolve().parents[1]
CONTROLS = ("model", "safety", "permissions", "acceptance", "timeout_seconds")
OUTCOMES = ("missing_knowledge", "missed_retrieval", "ignored_evidence", "implementation_error")
MEASURE = ("first_useful_ms", "calls", "input_tokens", "output_tokens", "cost",
           "review_minutes", "violations", "corrections")
LAYERS = dict(code="A", native="B", knowledge="C", config="D")


def require(ok, message):
    if not ok:
        raise ValueError(message)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def export(repo, task, arm, root):
    """Export only reviewed regular-file blobs at the full pre-solution revision."""
    commit = task["code_ref"]
    require(re.fullmatch(r"[a-f0-9]{40}(?:[a-f0-9]{24})?", commit), "Need a full code_ref")

    def git(*args):
        return subprocess.check_output(
            ["git", "--no-replace-objects", "-C", repo, *args], timeout=60,
            env={**os.environ, "GIT_NO_LAZY_FETCH": "1", "GIT_TERMINAL_PROMPT": "0"})

    require(git("cat-file", "-t", commit) == b"commit\n", "Not a commit")
    paths = {}
    for layer, first in LAYERS.items():
        for path in task["files"][layer]:
            parts = PurePosixPath(path).parts
            require(parts and not path.startswith("/") and "\\" not in path
                    and not {".git", ".", "..", ""}.intersection(path.lower().split("/"))
                    and path not in paths, "Unsafe or duplicate path")
            paths[path] = arm >= first
    for entry in git("ls-tree", "-r", "-z", commit).split(b"\0")[:-1]:
        meta, name = entry.split(b"\t", 1)
        name = os.fsdecode(name)
        if name not in paths:
            continue
        mode, kind, oid = meta.split()
        require(kind == b"blob" and mode in [b"100644", b"100755"], "Non-regular input")
        if paths.pop(name):
            dest = root / name
            dest.parent.mkdir(parents=True, exist_ok=True)
            with dest.open("xb") as f:
                f.write(git("cat-file", "blob", oid.decode()))
            if mode == b"100755":
                dest.chmod(0o700)
    require(not paths, "Input missing at this revision")


def private_session(driver, root, client, arm, task, controls, binary, env=None):
    # This envelope is for the trusted host only. The agent gets the mounted tree and task.
    request = {key: task[key] for key in ["id", "task", "paths", "as_of", "code_ref"]}
    request.update(schema="trial-session.v1", client=client, arm=arm,
                   controls=controls, binary=str(binary) if arm >= "D" else None)
    if arm == "F":
        request.update(schema="trial-session.v2", retrieval="fallback")
    result = subprocess.run([driver], cwd=root, input=json.dumps(request), text=True, env=env,
                            capture_output=True, timeout=controls["timeout_seconds"])
    require(result.returncode == 0, "Driver failed. Discard incomplete batch.")
    obs = json.loads(result.stdout)
    version = "v2" if arm == "F" else "v1"
    require(obs["schema"] == f"trial-observation.{version}", "Unknown driver protocol")
    require(obs["failure"] is None or obs["failure"] in OUTCOMES, "Unknown failure")
    for key in ("before_action", "accepted", "first_pass"):
        require(isinstance(obs[key], bool) or (key == "before_action" and obs[key] is None),
                "Missing action or acceptance judgement")
    for key in MEASURE:
        if obs[key] is not None:
            require(type(obs[key]) in (int, float) and math.isfinite(obs[key]) and obs[key] >= 0,
                    "Invalid measurement")
    require(obs["accepted"] or obs["failure"], "Classify rejected work")
    require(obs["accepted"] or not obs["first_pass"], "Inconsistent acceptance")
    require(obs["snapshot_id"] is None or re.fullmatch("[0-9a-f]{64}", obs["snapshot_id"]),
            "Invalid snapshot")
    require(re.fullmatch("[a-zA-Z0-9_-]{1,48}", obs["outcome"]), "Invalid outcome")
    return obs


def fallback_details(profile, obs):
    """Check that the driver used the requested provider before accepting a new arm."""
    route = obs["retrieval"]
    if route is not None:
        require(route["mode"] == "fallback" and route["route"] in ("lexical", "semantic"),
                "Unexpected fallback route")
        keys = {"mode", "route"}
        if route["route"] == "semantic":
            keys.update(("provider_fingerprint", "threshold_revision"))
            require(route["provider_fingerprint"] == profile["provider_fingerprint"]
                    and route["threshold_revision"] == profile["profile"]["threshold_revision"],
                    "Changed retrieval provider")
        require(set(route) == keys, "Unexpected or degraded fallback result")
        require(obs["snapshot_id"] == profile["snapshot_id"], "Changed knowledge snapshot")
    else:
        require(not obs["ids"] and obs["snapshot_id"] is None, "Missing fallback route")
    return dict(provider_fingerprint=profile["provider_fingerprint"],
                threshold_revision=profile["profile"]["threshold_revision"],
                index_bytes=profile["bytes"], retrieval=route)


def session(task, arm, client, repeat, binary, driver, controls, repo, model=None):
    steps = [layer for layer, first in LAYERS.items() if arm >= first]
    env, profile = None, None
    with tempfile.TemporaryDirectory(prefix="openctx-trial-") as tmp, tempfile.TemporaryDirectory() as cache:
        root = Path(tmp)
        if driver:
            export(repo, task, arm, root)
        else:
            trial_smoke.prepare(root, task, arm)
        if arm >= "D":
            args = ["add", client["agent"]]
            if arm in ("D", "F"):
                args += ["--no-mcp", "--no-hooks"]
            subprocess.run([binary, *args], cwd=root, capture_output=True, check=True, timeout=30)
            steps.append("openctx " + " ".join(args))
            if not driver and task["kind"] == "missing":
                (root / "knowledge/rules/refund.md").unlink()
                steps.append("removed the scripted refund rule after setup")
        if arm == "F":
            env = dict(os.environ, XDG_CACHE_HOME=cache)
            profile = json.loads(subprocess.check_output(
                [binary, "index", "build", "--model-dir", model, "--format", "json"],
                cwd=root, env=env, timeout=600))
            require(profile["schema"] == "index.v1", "Unknown index report")
            steps.append("openctx index build with pinned local profile")
        started = monotonic()
        if driver:
            obs = private_session(driver, root, client, arm, task, controls, binary, env)
        else:
            obs = trial_smoke.smoke(binary, root, task, arm, env)
        elapsed = round((monotonic() - started) * 1000, 3)

    def ids(values):
        require(isinstance(values, list) and all(isinstance(v, str) for v in values),
                "Expected a list of IDs")
        return set(values)

    seen, full = ids(obs["ids"]), ids(obs["full"])
    require(full <= seen, "Full delivery without a delivered ID")
    mandatory, forbidden, relevant = map(ids, [task["mandatory"], task["forbidden"], task["relevant"]])
    applied = None if obs["applied"] is None else len(mandatory & ids(obs["applied"]))
    fields = (*MEASURE, "before_action", "first_pass", "accepted", "failure", "outcome", "snapshot_id")
    row = dict(task=task["id"], kind=task["kind"], as_of=task["as_of"], code_ref=task["code_ref"],
                client=client["name"], arm=arm, repeat=repeat, setup=steps, elapsed_ms=elapsed,
                mandatory=len(mandatory), seen=len(mandatory & seen), full=len(mandatory & full),
                applied=applied, missing=sorted(mandatory - full), exposed=sorted(forbidden & seen),
                relevant=bool(seen & relevant) if relevant else None,
                false_positive=bool(seen) if task["kind"] == "empty" else None,
                **{k: obs[k] for k in fields})
    if profile:
        row["fallback"] = fallback_details(profile, obs)
    return row


def summarize(rows):
    def ratio(key, denom=None):
        data = [r for r in rows if r[key] is not None]
        return [sum(r[key] for r in data), sum(r[denom] for r in data) if denom else len(data)]

    accepted = ratio("accepted")[0]
    cost, n = ratio("cost")
    return dict(sessions=len(rows), failures=dict(Counter(r["failure"] for r in rows if r["failure"])),
                exposures=sum(bool(r["exposed"]) for r in rows),
                cost_per_accepted=round(cost / accepted, 6) if accepted and n == len(rows) else None,
                **{k: ratio(k, "mandatory") for k in ("seen", "full", "applied")},
                **{k: ratio(k) for k in ("before_action", "accepted", "first_pass", "relevant",
                                          "false_positive", "elapsed_ms", *MEASURE)})


def compare(rows):
    """All exposures and every lost complete rule require individual investigation."""
    alerts, previous = [], {}
    for r in sorted(rows, key=lambda row: row["arm"]):
        key = (r["client"], r["task"], r["repeat"])
        new = set(r["missing"]) - previous.get(key, set(r["missing"]))
        previous[key] = set(r["missing"])
        if r["exposed"] or new or (r["arm"] >= "D" and r["missing"]):
            alerts.append({k: r[k] for k in ("task", "client", "repeat", "arm", "missing", "exposed")})
    return alerts


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=ROOT / "target/debug/openctx")
    parser.add_argument("--fallback-model", type=Path, help="Local E5 assets for extra CLI arm F")
    parser.add_argument("--seed", type=int, default=321)
    parser.add_argument("--repeat", type=int, default=1, help="number of tasks to run twice")
    parser.add_argument("--manifest", type=Path)
    parser.add_argument("--driver", type=Path)
    args = parser.parse_args()
    require(bool(args.manifest) == bool(args.driver), "Supply both private inputs or neither")
    binary = args.binary.resolve(strict=True)
    model = args.fallback_model.resolve(strict=True) if args.fallback_model else None
    arms = "ABCDEF" if model else "ABCDE"
    controls, repo, driver = {}, None, None
    if args.manifest:
        driver = args.driver.resolve(strict=True)
        require(not any(p.resolve().is_relative_to(ROOT) for p in (args.manifest, driver)),
                "Keep private inputs outside the repository")
        source = args.manifest.read_bytes()
        manifest = json.loads(source)
        require(manifest["schema"] == "trial-manifest.v1", "Unknown manifest")
        repo = Path(manifest["repo"]).resolve(strict=True)
        clients, tasks = manifest["clients"], manifest["tasks"]
        controls = {k: manifest["controls"][k] for k in CONTROLS}
        require(all(controls.values()) and 0 < controls["timeout_seconds"] <= 86400, "Invalid controls")
    else:
        clients = [dict(agent="codex", name="scripted")]
        tasks = list(trial_smoke.tasks())
        source = json.dumps(tasks, sort_keys=True).encode()
    require(len({t["id"] for t in tasks}) == len(tasks) > 0, "Need unique tasks")
    require(len({c["name"] for c in clients}) == len(clients) > 0, "Need unique clients")
    require(all(c["agent"] in ("claude", "codex", "pi", "opencode") for c in clients), "Unknown agent")
    rng = random.Random(args.seed)
    order = [(task, 0) for task in tasks] + [(t, 1) for t in rng.sample(tasks, args.repeat)]
    rng.shuffle(order)
    rows = []
    for task, repeat in order:
        for client in clients:
            for arm in rng.sample(arms, len(arms)):
                rows.append(session(task, arm, client, repeat, binary, driver, controls, repo, model))
    by_client = {c["name"]: {a: summarize([r for r in rows if r["arm"] == a and r["client"] == c["name"]])
                              for a in arms} for c in clients}
    alerts = compare(rows)
    print(json.dumps(dict(schema="trials.v2" if model else "trials.v1", mode="private" if driver else "smoke",
                          seed=args.seed, manifest_sha256=digest(source),
                          binary_sha256=digest(binary.read_bytes()), task_count=len(tasks),
                          clients=by_client, sessions=rows, investigate=alerts),
                     sort_keys=True, allow_nan=False, indent=2))
    if alerts:
        raise SystemExit(5)


if __name__ == "__main__":
    main()
