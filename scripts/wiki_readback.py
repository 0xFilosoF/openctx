"""Verify one reviewed publication and write a fresh private baseline. Never contact Wiki.js."""

import argparse
import hashlib
from html.parser import HTMLParser
import json
import os
from pathlib import Path


class Render(HTMLParser):
    def __init__(self):
        super().__init__()
        self.text = []
        self.links = []

    def handle_starttag(self, tag, attrs):
        if tag in {"p", "br", "li", "pre", "div", "hr", "h1", "h2", "h3", "h4", "h5", "h6"}:
            self.text.append(" ")
        if tag == "a":
            self.links.append(dict(attrs).get("href"))
        if tag in {"script", "iframe", "style", "object"}:
            raise ValueError("Unexpected active content")

    def handle_data(self, data):
        self.text.append(data)


def verify(update, live, render):
    """Call only after an authorized editor publishes the reviewed candidate."""
    if (update["schema"] != "wiki-update.v1" or update["operation"] not in ("patch", "create")
            or update["alert_owner"] or update["conflicts"] or update["reasons"]):
        raise ValueError("No publishable candidate")
    copy = update["candidate"]
    if (live["schema"] != "wiki-live.v1" or live["state"] != "present"
            or render["schema"] != "wiki-render.v1" or live["path"] != copy["path"]
            or live["locale"] != copy["page"]["locale"] or live["title"] != copy["title"]
            or not live["remote_id"] or not live["revision"] or live["revision"] == update["expected_revision"]
            or (update["operation"] == "patch" and update["remote_id"] != live["remote_id"])
            or any(live[k] != render[k] for k in ("remote_id", "revision", "path", "locale"))):
        raise ValueError("Missing or unexpected identity, route, locale or revision")
    if (live["markdown"] != copy["markdown"] or live["sha256"] != copy["sha256"]
            or hashlib.sha256(live["markdown"].encode()).hexdigest() != live["sha256"]):
        raise ValueError("Stored Markdown differs from the approved copy")
    parsed = Render()
    parsed.feed(render["html"])
    parsed.close()
    if (" ".join("".join(parsed.text).split()) != update["presentation"]["text"]
            or parsed.links != update["presentation"]["links"]):
        raise ValueError("Stale render or changed links")
    return dict(schema="wiki-baseline.v1", remote_id=live["remote_id"],
                revision=live["revision"], published=copy)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("update", "live", "render", "out"):
        parser.add_argument("--" + key, type=Path, required=True)
    args = parser.parse_args()
    try:
        baseline = verify(*(json.loads(path.read_bytes()) for path in (args.update, args.live, args.render)))
    except (ValueError, KeyError, TypeError, OSError):
        raise SystemExit("Read-back failed. Preserve the previous baseline and inspect the live page.")
    payload = (json.dumps(baseline, ensure_ascii=False, sort_keys=True) + "\n").encode()
    with os.fdopen(os.open(args.out, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600), "wb") as stream:
        stream.write(payload)
        stream.flush()
        os.fsync(stream.fileno())


if __name__ == "__main__":
    main()
