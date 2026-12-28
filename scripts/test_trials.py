"""Regression tests for the host protocol. No real agents or private inputs."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from trial_quality import analyze
from trials import compare, digest, export, fallback_details, ROOT, summarize


class Trials(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = root = Path(tmp.name)

        def git(*args):
            return subprocess.check_output(
                ["git", "-c", "user.name=fixture", "-c", "user.email=fixture@example.invalid",
                 "-c", "commit.gpgsign=false", *args], cwd=root, text=True).strip()

        git("init", "--quiet")
        files = dict(code=["source"], native=["CLAUDE.md", "AGENTS.md", "GLOSSARY.md", "docs/adr/retries.md"], knowledge=["knowledge/x.md"],
                     config=["openctx.toml"])
        (root / "knowledge").mkdir()
        (root / "knowledge/x.md").write_text("---\ntype: Rule\ntitle: X\n---\nRule.\n")
        (root / "openctx.toml").write_text('schema=1\n[[bundles]]\nalias="local"\nroot="knowledge"\n')
        (root / "docs/adr").mkdir(parents=True)
        for path in ("CLAUDE.md", "AGENTS.md"):
            (root / path).write_text("See [Terms](GLOSSARY.md) and [Decision](docs/adr/retries.md).")
        (root / "GLOSSARY.md").write_text("An attempt is one delivery.")
        (root / "docs/adr/retries.md").write_text("Keep one event ID across attempts.")
        (root / "source").write_text("before")
        git("add", ".")
        git("commit", "-qm", "before")
        self.task = dict(id="fixture", kind="review", task="Review code", code_ref=git("rev-parse", "HEAD"),
                         files=files, paths=["source"], mandatory=[], forbidden=["local:hidden"],
                         relevant=[], as_of="2026-12-01T00:00:00Z")
        (root / "source").write_text("later")
        git("commit", "-qam", "after")

    def test_linked_native_documents_are_frozen_and_isolated(self):
        (self.root / "GLOSSARY.md").write_text("Later revision")
        for arm in "ABCDE":
            with self.subTest(arm=arm), tempfile.TemporaryDirectory() as output:
                dest = Path(output)
                export(self.root, self.task, arm, dest)
                for name in self.task["files"]["native"]:
                    self.assertEqual((dest / name).is_file(), arm >= "B")
                if arm >= "B":
                    self.assertEqual((dest / "GLOSSARY.md").read_text(), "An attempt is one delivery.")
                    self.assertNotIn("event ID", (dest / "AGENTS.md").read_text())
                self.assertEqual((dest / "knowledge/x.md").is_file(), arm >= "C")

    def test_isolated_replay(self):
        root = self.root
        driver = root / "driver"
        driver.write_text("""#!/usr/bin/env python3
from pathlib import Path
import sys,json
req=json.load(sys.stdin)
a=req["arm"]
assert req["schema"]=="trial-session.v1" and "forbidden" not in req
assert Path("source").read_text()=="before" and not Path(".git").exists()
assert Path("CLAUDE.md").exists()==Path("AGENTS.md").exists()==(a>="B")
if a>="B":
    import re
    assert Path("CLAUDE.md").read_text()==Path("AGENTS.md").read_text()
    links=re.findall(r"[(]([^)]+)[)]", Path("CLAUDE.md").read_text())
    assert [Path(link).read_text() for link in links]==[
        "An attempt is one delivery.", "Keep one event ID across attempts."]
assert Path("knowledge/x.md").exists()==(a>="C")
assert Path("openctx.toml").exists()==(a>="D")
assert Path(".codex/config.toml").exists()==(a=="E")
assert not Path("session").exists()
Path("session").touch()
print(json.dumps(dict(schema="trial-observation.v1",ids=[],full=[],applied=[],first_pass=True,
 accepted=True,violations=0,corrections=0,review_minutes=1,cost=0.25,input_tokens=20,output_tokens=5,
 calls=1,first_useful_ms=None,before_action=False,failure=None,outcome="done",snapshot_id=None)))
""")
        driver.chmod(0o700)
        manifest = root / "manifest.json"
        manifest.write_text(json.dumps(dict(schema="trial-manifest.v1", repo=str(root),
            clients=[dict(name="fixture-1", agent="codex")], tasks=[self.task],
            controls=dict(model="scripted", safety="fixed", permissions="fixed",
                          acceptance="fixture", timeout_seconds=15))))
        report = json.loads(subprocess.check_output([sys.executable, ROOT / "scripts/trials.py",
                                                     "--manifest", manifest, "--driver", driver]))
        self.assertEqual(len(report["sessions"]), 10)
        self.assertEqual(report["clients"]["fixture-1"]["E"]["cost_per_accepted"], 0.25)
        self.assertNotIn("Review code", json.dumps(report))
        self.assertIn("scripted", analyze(report, manifest.read_bytes())["blockers"])
        report_path = root / "report.json"
        report_path.write_text(json.dumps(report))
        gate = subprocess.run([sys.executable, ROOT / "scripts/trial_quality.py",
                               report_path, "--manifest", manifest, "--gate"], capture_output=True)
        self.assertEqual(gate.returncode, 5)
        self.assertFalse(json.loads(gate.stdout)["improved"])

    def test_fallback_requires_the_same_snapshot_and_provider(self):
        profile = dict(provider_fingerprint="a"*64, snapshot_id="b"*64, bytes=123,
                       profile=dict(threshold_revision="pinned"))
        route = dict(mode="fallback", route="semantic", provider_fingerprint="a"*64,
                     threshold_revision="pinned")
        obs = dict(ids=["local:x"], snapshot_id="b"*64, retrieval=route)
        self.assertEqual(fallback_details(profile, obs)["retrieval"], route)
        for bad in [None, dict(route, mode="semantic"), dict(route, provider_fingerprint="c"*64),
                    dict(route, threshold_revision="other"),
                    dict(mode="fallback", route="lexical", degraded_reason="index_invalid")]:
            with self.assertRaises(ValueError):
                fallback_details(profile, dict(obs, retrieval=bad))
        with self.assertRaises(ValueError):
            fallback_details(profile, dict(obs, snapshot_id="c"*64))

    def test_paths(self):
        for path in ["../escape", "/tmp/input", "a/.git/x", "source", "absent"]:
            self.task["files"]["native"] = [path]
            with tempfile.TemporaryDirectory() as output, self.assertRaises(ValueError):
                export(self.root, self.task, "C", Path(output))

    def test_every_loss(self):
        rows = [dict(client="test", task="task", repeat=0, arm=a, missing=m, exposed=x)
                for a, m, x in [("A", ["a"], []), ("B", [], []), ("C", ["a"], []),
                                ("D", [], ["b"]), ("E", ["c"], [])]]
        self.assertEqual([x["arm"] for x in compare(rows)], list("CDE"))


class Quality(unittest.TestCase):
    @staticmethod
    def totals(report):
        for name, summary in report["clients"].items():
            for arm in summary:
                summary[arm] = summarize([row for row in report["sessions"]
                                          if row["client"] == name and row["arm"] == arm])

    def fixture(self, arms="ABCDE", names=("fast",)):
        task = dict(id="retry", code_ref="a"*40, as_of="2026-12-01T00:00:00Z",
                    kind="implementation", mandatory=["local:x"], forbidden=["local:private"])
        controls = dict(model="fixture-v1", acceptance="tests", permissions="fixed",
                        safety="fixed", timeout_seconds=15)
        source = json.dumps(dict(schema="trial-manifest.v1", controls=controls,
                                 tasks=[task], clients=[dict(name=n, agent="codex") for n in names])).encode()
        # The baseline needs a correction. The candidate solves it in one pass
        # despite higher spend. Extra context is immaterial to the score.
        sessions = [
            dict(client=name, task=task["id"], kind=task["kind"], as_of=task["as_of"],
                 code_ref=task["code_ref"], mandatory=1, arm=arm, repeat=repeat,
                 seen=int(arm >= "C"), full=int(arm >= "C"), applied=1, violations=0,
                 missing=[] if arm >= "C" else ["local:x"], exposed=[],
                 first_pass=arm >= "D", accepted=True, cost=10 if arm >= "D" else 1,
                 failure=None, before_action=True, relevant=None, false_positive=None,
                 elapsed_ms=2, first_useful_ms=None, calls=1, review_minutes=None,
                 input_tokens=None, output_tokens=None, corrections=None)
            for name in names for arm in arms for repeat in (0, 1)]
        report = dict(schema="trials.v2" if "F" in arms else "trials.v1", mode="private", seed=321,
                      manifest_sha256=digest(source), binary_sha256="b"*64, task_count=1,
                      sessions=sessions, clients={name: dict.fromkeys(arms) for name in names},
                      investigate=[])
        self.totals(report)
        return report, source

    def test_outcome_over_cost_and_delivery(self):
        report, source = self.fixture("ABCDEF")
        result = analyze(report, source, "B", "F")
        self.assertTrue(result["improved"])
        self.assertEqual(result["clients"]["fast"]["win"], 2)
        self.assertFalse(analyze(report, source, "B", "C")["improved"])
        self.assertEqual(analyze(report, source, "B", "C")["clients"]["fast"]["tie"], 2)

    def test_every_client_needs_a_win(self):
        report, source = self.fixture(names=("fast", "other"))
        for row in report["sessions"]:
            if row["client"] == "fast":
                row["first_pass"] = True
        self.totals(report)
        result = analyze(report, source)
        self.assertEqual(result["blockers"], ["client_without_win"])
        self.assertFalse(result["improved"])

    def test_one_regression_blocks_both_clients(self):
        report, source = self.fixture(names=("fast", "other"))
        # Make just one of the four pairs worse than the native control.
        for row in report["sessions"]:
            if row["client"] == "other" and row["repeat"] == 1:
                row["first_pass"] = row["arm"] == "B"
        self.totals(report)
        result = analyze(report, source)
        self.assertFalse(result["improved"])
        self.assertIn("regression", result["blockers"])
        self.assertEqual(result["clients"]["fast"]["win"], 2)
        self.assertEqual(result["clients"]["other"]["loss"], 1)
        self.assertEqual(result["pairs"][-1]["repeat"], 1)

    def test_missing_judgements_and_safety(self):
        for changed, reason in [
            (dict(violations=None), "unobserved"), (dict(accepted=None), "unobserved"),
            (dict(first_pass=None), "unobserved"), (dict(applied=None), "unobserved"),
            (dict(violations=1), "regression"), (dict(applied=0), "regression"),
            (dict(first_pass=False, accepted=False, failure="implementation_error"), "regression"),
            (dict(full=0, missing=["local:x"]), "evidence_alert"),
            (dict(exposed=["local:private"]), "evidence_alert"),
        ]:
            with self.subTest(changed):
                report, source = self.fixture()
                report["sessions"][-1].update(changed)
                self.totals(report)
                result = analyze(report, source)
                self.assertIn(reason, result["blockers"])
                self.assertFalse(result["improved"])

    def test_repeat_subset_uses_manifest_order_and_seed(self):
        report, source = self.fixture()
        manifest = json.loads(source)
        manifest["tasks"].append(dict(manifest["tasks"][0], id="cancel"))
        source = json.dumps(manifest).encode()
        originals = [row for row in report["sessions"] if not row["repeat"]]
        report.update(manifest_sha256=digest(source), task_count=2)
        report["sessions"].extend(dict(row, task="cancel") for row in originals)
        self.totals(report)
        # Seed 321 picks cancel. Reassigning the whole repeat to retry leaves
        # the counts unchanged but invalidates the pair.
        with self.assertRaisesRegex(ValueError, "seed"):
            analyze(report, source)
        report["seed"] = 42
        report["sessions"].reverse()
        self.assertTrue(analyze(report, source)["improved"])

    def test_manifest_controls_need_the_original_types(self):
        for changed in [dict(timeout_seconds=True), dict(acceptance=1), dict(safety=" ")]:
            report, source = self.fixture()
            manifest = json.loads(source)
            manifest["controls"].update(changed)
            source = json.dumps(manifest).encode()
            report["manifest_sha256"] = digest(source)
            with self.assertRaisesRegex(ValueError, "controls"):
                analyze(report, source)

    def test_incomplete_or_unobserved_other_arms(self):
        report, source = self.fixture()
        report["sessions"] = [s for s in report["sessions"] if not s["repeat"]]
        with self.assertRaisesRegex(ValueError, "sessions"):
            analyze(report, source)
        self.totals(report)
        self.assertTrue(analyze(report, source)["improved"])
        report["sessions"][0]["applied"] = None
        self.totals(report)
        result = analyze(report, source)
        self.assertIn("unobserved", result["blockers"])
        self.assertFalse(result["improved"])

    def test_reject_invalid_types_and_inconsistent_totals(self):
        for mutate in [lambda r: r.update(seed=False), lambda r: r.update(task_count=True),
                       lambda r: r.update(investigate=None), lambda r: r.update(binary_sha256=None),
                       lambda r: r["sessions"][0].update(repeat=False),
                       lambda r: r["sessions"][0].update(violations=False),
                       lambda r: r["sessions"][0].update(exposed=["local:unknown"]),
                       lambda r: r["clients"]["fast"]["A"].update(sessions=2.0),
                       lambda r: r["clients"]["fast"]["B"].update(first_pass=[False, 2]),
                       lambda r: r["clients"]["fast"]["E"].update(applied=[1, 2])]:
            report, source = self.fixture()
            mutate(report)
            with self.assertRaises(ValueError):
                analyze(report, source)

    def test_first_pass_excludes_failures_and_corrections(self):
        for changed in [dict(failure="implementation_error"), dict(corrections=2)]:
            report, source = self.fixture()
            for row in report["sessions"]:
                if row["arm"] == "E":
                    row.update(changed)
            self.totals(report)
            with self.assertRaisesRegex(ValueError, "First pass"):
                analyze(report, source)

    def test_shared_violation_blocks_gain_on_another_pair(self):
        report, source = self.fixture()
        for row in report["sessions"]:
            if row["repeat"]:
                row["violations"] = 1
        self.totals(report)
        result = analyze(report, source)
        self.assertEqual(result["clients"]["fast"]["win"], 1)
        self.assertIn("candidate_violation", result["blockers"])
        self.assertFalse(result["improved"])

    def test_unverified_or_scripted_inputs_never_pass(self):
        report, source = self.fixture()
        self.assertFalse(analyze(report)["improved"])
        with self.assertRaises(ValueError):
            analyze(report, source+b" ")
        scripted = source.replace(b"fixture-v1", b"scripted")
        report["manifest_sha256"] = digest(scripted)
        self.assertFalse(analyze(report, scripted)["improved"])
        report["mode"] = "smoke"
        self.assertFalse(analyze(report)["improved"])

    def test_reject_incomplete_or_unpaired_data(self):
        for mutate in [lambda rows: rows.pop(), lambda rows: rows.append(rows[0]),
                       lambda rows: rows[0].update(code_ref="b"*40),
                       lambda rows: rows[0].update(as_of="2026-12-02T00:00:00Z"),
                       lambda rows: rows[-1].update(exposed=None),
                       lambda rows: rows[-1].update(first_pass="yes")]:
            report, source = self.fixture()
            mutate(report["sessions"])
            with self.assertRaises(ValueError):
                analyze(report, source)


if __name__ == "__main__":
    unittest.main()
