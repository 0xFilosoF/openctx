#!/bin/sh
# Exercise a maintainer's reviewed patch in a disposable repository only.
set -eu
original="$PWD"
binary="$PWD/target/debug/openctx"
adapter="$PWD/scripts/review_ci.py"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cd "$tmp"
git init -q
"$binary" init >/dev/null
mkdir -p src
echo 'fn send() {}' > src/send.rs
git add .
git -c user.name=Fixture -c user.email=fixture@example.invalid -c commit.gpgsign=false \
    -c core.hooksPath=/dev/null commit -qm 'Synthetic implementation'
cat > .openctx/knowledge/retry.md <<'RULE'
---
type: Rule
status: draft
title: Retry
x-openctx-paths: [src/**]
x-vendor: retained
---
Keep the same event ID on retries.
RULE
"$binary" check --strict
"$binary" pack --path src/send.rs --require local:retry --allow-drafts --format json >/dev/null
# The fixture represents a separate maintainer's approval.
sed 's/status: draft/status: stable/' .openctx/knowledge/retry.md > approved
mv approved .openctx/knowledge/retry.md
git add .openctx/knowledge/retry.md
git diff --cached --no-ext-diff --no-textconv -- .openctx/knowledge/retry.md > approved.patch
git restore --staged --worktree -- .openctx/knowledge/retry.md
for attempt in 1 2
do
    if ! git apply --reverse --check approved.patch 2>/dev/null
    then
        git apply --check approved.patch
        git apply approved.patch
    fi
    "$binary" check --strict
    "$binary" pack --path src/send.rs --require local:retry --format json > "packet.$attempt" \
        --as-of 2026-12-01T00:00:00Z
done
cmp packet.1 packet.2
grep -q 'x-vendor: retained' .openctx/knowledge/retry.md
test "$(find .openctx/knowledge -name '*.md' | wc -l)" -eq 1

cat >> .openctx/config.toml <<'POLICY'

[[policies]]
id = "delivery"
paths = ["src/**"]
require = ["local:retry"]
POLICY
echo 'fn send() { /* changed */ }' > src/send.rs
git add src/send.rs
git -c user.name=Fixture -c user.email=fixture@example.invalid -c commit.gpgsign=false \
    -c core.hooksPath=/dev/null commit -qm 'Synthetic change'
status=0
python3 "$adapter" --binary "$binary" --base HEAD~1 --out review > summary.md || status=$?
test "$status" -eq 5
grep -q 'Unresolved protected rules · 1' summary.md
grep -q 'local:retry' review/proposal.json
(cd "$original" && cargo run --locked --example validate -- "$tmp/review/drift.json" "$tmp/review/proposal.json")
