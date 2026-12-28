"""Compare paired implementation outcomes in a trials.v1 or trials.v2 report."""

import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
import random
import re

from trials import CONTROLS, OUTCOMES, compare, digest, require, summarize


def check_counts(summary, rows):
    """Match the runner's integer counters even when the sessions have been reordered."""
    actual = summarize(rows)
    for key in ("sessions", "exposures", "failures", "seen", "full", "applied",
                "accepted", "first_pass", "violations"):
        # Python equality treats true as 1, including inside arrays.
        require(key in summary and json.dumps(summary[key], sort_keys=True) ==
                json.dumps(actual[key], sort_keys=True), f"Inconsistent {key} summary")


def pairs(report, manifest, baseline, candidate):
    """Check that the trial matrix is complete before comparing any outcomes."""
    arms = set({"trials.v1": "ABCDE", "trials.v2": "ABCDEF"}[report["schema"]])
    require(baseline in arms and candidate in arms and baseline != candidate, "Choose distinct arms")
    require(type(report["seed"]) is int and type(report["task_count"]) is int,
            "Expected integer seed and task count")
    require(isinstance(report["sessions"], list) and isinstance(report["investigate"], list),
            "Expected session and investigation lists")
    require(all(re.fullmatch(r"[a-f0-9]{64}", report[k] or "")
                for k in ("manifest_sha256", "binary_sha256")), "Missing or invalid trial digest")
    clients = report["clients"]
    tasks = {}
    if manifest:
        names = [c["name"] for c in manifest["clients"]]
        require(all(c["agent"] in ("claude", "codex", "pi", "opencode") for c in manifest["clients"]),
                "Unknown agent")
        require(set(names) == set(clients) and len(names) == len(clients), "Client list changed")
        tasks = {t["id"]: t for t in manifest["tasks"]}
        require(len(tasks) == len(manifest["tasks"]) == report["task_count"], "Task count changed")

    matrix = defaultdict(dict)
    pins = {}
    for row in report["sessions"]:
        client, task, repeat, arm = (row[k] for k in ("client", "task", "repeat", "arm"))
        require(all(isinstance(value, str) for value in (client, task, row["as_of"], row["kind"])),
                "Invalid session identity")
        key = (client, task, repeat)
        require(client in clients and arm in arms and arm not in matrix[key], "Unknown or duplicate session")
        require(type(repeat) is int and repeat in (0, 1), "Invalid repeat")
        if report["mode"] == "private":
            require(re.fullmatch(r"[a-f0-9]{40}(?:[a-f0-9]{24})?", row["code_ref"] or ""),
                    "Missing code reference")
        pin = (row["code_ref"], row["as_of"], row["kind"], row["mandatory"])
        require(row["as_of"] and pins.setdefault(task, pin) == pin, "Task controls changed")
        for label in ("missing", "exposed"):
            ids = row[label]
            require(isinstance(ids, list) and all(isinstance(i, str) for i in ids)
                    and len(ids) == len(set(ids)), "Invalid evidence IDs")
        if report["mode"] == "private" and row["accepted"] is False:
            require(row["failure"] in OUTCOMES, "Missing rejection reason")
        if manifest:
            require(task in tasks, "Unexpected task")
            expected = tasks[task]
            ids = set(expected["mandatory"])
            require(pin == (expected["code_ref"], expected["as_of"], expected["kind"], len(ids))
                    and set(row["missing"]) <= ids and set(row["exposed"]) <= set(expected["forbidden"]),
                    "Task differs from manifest")
        require(all(type(row[k]) is int for k in ("full", "seen", "mandatory"))
                and 0 <= row["full"] <= row["seen"] <= row["mandatory"]
                and row["mandatory"] - row["full"] == len(set(row["missing"])),
                "Inconsistent evidence counts")
        matrix[key][arm] = row

    require(clients and len(pins) == report["task_count"] > 0, "Empty or incomplete trial")
    repeats = {task for _, task, repeat in matrix if repeat == 1}
    if manifest:
        # The runner samples from manifest order before shuffling the sessions.
        selected = random.Random(report["seed"]).sample(manifest["tasks"], len(repeats))
        require(repeats == {t["id"] for t in selected}, "Repeated tasks differ from seed")
    expected = {(t, 0) for t in pins} | {(t, 1) for t in repeats}
    for client, summary in clients.items():
        require(set(summary) == arms, "Unexpected summary arms")
        for task, repeat in sorted(expected):
            rows = matrix[client, task, repeat]
            require(set(rows) == arms, "Incomplete arm set")
            scores = {a: success(row) for a, row in rows.items()}
            yield client, task, repeat, rows, scores
        for arm in arms:
            check_counts(summary[arm], [matrix[client, t, r][arm] for t, r in expected])


def success(row):
    """The host judges application from behavior, independently of seeing an ID."""
    accepted, first = row["accepted"], row["first_pass"]
    violations, applied = row["violations"], row["applied"]
    for value in (accepted, first):
        require(value is None or type(value) is bool, "Invalid acceptance")
    for value in (violations, applied, row["corrections"]):
        require(value is None or type(value) is int and value >= 0, "Invalid judgment")
    require(applied is None or applied <= row["mandatory"], "Invalid application count")
    if first is True:
        require(accepted is not False and row["failure"] is None and not row["corrections"],
                "First pass contradicts a rejection, failure or correction")
    if None in (accepted, first, violations) or (row["mandatory"] and applied is None):
        return None
    return accepted and first and violations == 0 and (applied or 0) == row["mandatory"]


def analyze(report, source=None, baseline="B", candidate="E"):
    require(report["mode"] in ("private", "smoke"), "Unknown trial mode")
    manifest = None
    blockers = []
    if report["mode"] == "smoke":
        blockers.append("smoke")
    elif source is None:
        blockers.append("unverified_manifest")
    else:
        require(digest(source) == report["manifest_sha256"], "Manifest digest mismatch")
        manifest = json.loads(source)
        require(manifest["schema"] == "trial-manifest.v1", "Unknown manifest")
        controls = manifest["controls"]
        timeout = controls["timeout_seconds"]
        require(type(timeout) is int and 0 < timeout <= 86400 and
                all(isinstance(controls[k], str) and controls[k].strip()
                    for k in CONTROLS if k != "timeout_seconds"), "Incomplete controls")
        model = controls["model"].strip().lower()
        if "scripted" in model or model == "smoke" or any(
                name.strip().lower() == "scripted" for name in report["clients"]):
            blockers.append("scripted")

    clients = defaultdict(lambda: Counter(win=0, loss=0, tie=0, unobserved=0))
    details = []
    unobserved = False
    for client, task, repeat, rows, scores in pairs(report, manifest, baseline, candidate):
        before, after = rows[baseline], rows[candidate]
        old, new = scores[baseline], scores[candidate]
        unobserved |= None in scores.values()
        regressions = []
        if old is None or new is None:
            result = "unobserved"
        else:
            result = "tie" if old == new else "win" if new else "loss"
            if after["violations"] > before["violations"]:
                regressions.append("more_violations")
            if before["accepted"] and not after["accepted"]:
                regressions.append("lost_acceptance")
            if (after["applied"] or 0) < (before["applied"] or 0):
                regressions.append("fewer_applied")
        clients[client][result] += 1
        details.append(dict(client=client, task=task, repeat=repeat, result=result,
                            baseline_pass=old, candidate_pass=new, regressions=regressions))

    alerts = compare(report["sessions"])
    if unobserved:
        blockers.append("unobserved")
    if any(row["violations"] for row in report["sessions"] if row["arm"] == candidate):
        blockers.append("candidate_violation")
    if alerts or report["investigate"]:
        blockers.append("evidence_alert")
    if any(d["regressions"] or d["result"] == "loss" for d in details):
        blockers.append("regression")
    if any(not c["win"] for c in clients.values()):
        blockers.append("client_without_win")
    return dict(manifest_sha256=report["manifest_sha256"], binary_sha256=report["binary_sha256"],
                baseline=baseline, candidate=candidate, improved=not blockers, blockers=blockers,
                clients=clients, pairs=details, investigate=alerts)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path)
    parser.add_argument("--manifest", type=Path, help="Original private manifest for a positive verdict")
    parser.add_argument("--baseline", choices=list("ABCDEF"), default="B")
    parser.add_argument("--candidate", choices=list("ABCDEF"), default="E")
    parser.add_argument("--gate", action="store_true", help="Exit 5 unless all clients improve")
    args = parser.parse_args()
    try:
        source = args.manifest.read_bytes() if args.manifest else None
        result = analyze(json.loads(args.report.read_bytes()), source, args.baseline, args.candidate)
    except (OSError, ValueError, TypeError, KeyError, AttributeError) as error:
        parser.error(str(error))
    print(json.dumps(result, indent=2, sort_keys=True))
    if args.gate and not result["improved"]:
        raise SystemExit(5)


if __name__ == "__main__":
    main()
