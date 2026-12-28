"""Check local documentation paths, language hygiene and balanced Markdown fences."""

from pathlib import Path
import re

root = Path.cwd()
docs = [*root.glob("*.md"), *root.glob("docs/**/*.md"), *root.glob("skills/**/*.md"),
        *root.glob("examples/**/*.md"),
        *root.glob("compat/*.md"), *root.glob(".github/**/*.md")]
prefix = "https://github.com/0xFilosoF/openctx/blob/main/"
for doc in docs:
    data = doc.read_text()
    if not data.endswith("\n") or re.search(r"[\u0400-\u04ff]", data):
        raise SystemExit(f"Review English prose and line endings in {doc.name}")
    fence = None
    for line in data.splitlines():
        if line.startswith("```"):
            fence = None if fence else line
            continue
        if fence:
            continue
        for match in re.finditer(r"\]\(([^ )]+)\)", line):
            link = match.group(1).partition("#")[0]
            if link.startswith(prefix):
                dest = root / link[len(prefix):]
            elif not link or "://" in link:
                continue
            else:
                dest = doc.parent / link
            if not dest.exists():
                raise SystemExit(f"Broken link from {doc.name} to {link}")
    if fence:
        raise SystemExit(f"Unclosed fence in {doc.name}")
print(f"Checked {len(docs)} Markdown documents")
