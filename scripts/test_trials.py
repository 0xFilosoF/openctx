"""Regression tests for the host protocol. No real agents or private inputs."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from trials import compare, export, fallback_details, ROOT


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
        files = dict(code=["source"], native=["AGENTS.md", "GLOSSARY.md", "docs/adr/retries.md"], knowledge=["knowledge/x.md"],
                     config=["openctx.toml"])
        (root / "knowledge").mkdir()
        (root / "knowledge/x.md").write_text("---\ntype: Rule\ntitle: X\n---\nRule.\n")
        (root / "openctx.toml").write_text('schema=1\n[[bundles]]\nalias="local"\nroot="knowledge"\n')
        (root / "docs/adr").mkdir(parents=True)
        (root / "AGENTS.md").write_text("See [Terms](GLOSSARY.md) and [Decision](docs/adr/retries.md).")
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
assert Path("AGENTS.md").exists()==(a>="B")
if a>="B":
    import re
    links=re.findall(r"[(]([^)]+)[)]", Path("AGENTS.md").read_text())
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


if __name__ == "__main__":
    unittest.main()
