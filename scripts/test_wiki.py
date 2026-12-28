"""Offline publication checks. No browser, client credentials or wiki are needed."""

import json
from pathlib import Path
import subprocess
import unittest

from wiki_readback import verify


class Readback(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        out = Path("target/reports").resolve()
        current = out / "wiki-absent.json"
        current.write_text(json.dumps(dict(schema="wiki-live.v1", state="absent", locale="en",
                                           path="operations/retry-delivery")))
        raw = subprocess.check_output(["target/debug/openctx", "-C", "fixtures/wiki", "wiki",
            "reconcile", "--permissions", "permissions.toml", "--as-of", "2026-12-01T00:00:00Z",
            "--draft", out / "wiki-draft.json", "--current", current, "--create", "--format", "json"])
        (out / "wiki-update.json").write_bytes(raw)
        cls.update = json.loads(raw)
        copy = cls.update["candidate"]
        key = dict(remote_id="article", revision="r1", locale="en", path=copy["path"])
        cls.live = dict(**key, schema="wiki-live.v1", state="present", title=copy["title"],
                        markdown=copy["markdown"], sha256=copy["sha256"])
        html = """<h2 id="which-id-to-use">Which ID to use</h2>
<p><strong>Keep the original event ID on every retry.</strong> If the first attempt used
<code>evt-42</code>, use <code>evt-42</code> again on the second attempt.</p>
<h2>When to use a new ID</h2><p>For a new delivery, create a new event ID. For retries, see
<a href="#which-id-to-use">which ID to use</a>.</p><h2>Team notes</h2>"""
        cls.render = dict(**key, schema="wiki-render.v1", html=html)
        for name, value in [("live", cls.live), ("render", cls.render)]:
            (out / f"wiki-{name}.json").write_text(json.dumps(value))

    def test_create(self):
        baseline = verify(self.update, self.live, self.render)
        self.assertEqual(baseline["revision"], "r1")
        Path("target/reports/wiki-baseline.json").write_text(json.dumps(baseline))

    def test_failed_write(self):
        for changed in [dict(markdown="earlier"), dict(state="deleted"), dict(path="moved")]:
            with self.assertRaises(ValueError):
                verify(self.update, dict(self.live, **changed), self.render)
        with self.assertRaises(ValueError):
            verify(dict(self.update, operation="patch", remote_id="article", expected_revision="r1"),
                   self.live, self.render)

    def test_stale_render(self):
        html = self.render["html"]
        for changed in [dict(html=html.replace("evt-42", "old")), dict(locale="es"), dict(revision="r0"),
                        dict(html=html.replace("#which-id-to-use", "#wrong"))]:
            with self.assertRaises(ValueError):
                verify(self.update, self.live, dict(self.render, **changed))


if __name__ == "__main__":
    unittest.main()
