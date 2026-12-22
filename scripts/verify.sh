#!/bin/sh
set -eu
for file in scripts/*.sh
do
    sh -n "$file"
done
python3 scripts/docs.py
mkdir -p target/reports
(cd fixtures/eval && sha256sum --check held-out.sha256)
binary="$PWD/target/debug/openctx"
"$binary" -C examples/delivery check --strict
"$binary" -C examples/delivery pack --request request.v1.json > target/reports/delivery.json
cmp tests/golden/delivery.json target/reports/delivery.json
"$binary" -C examples/delivery pack --path src/delivery/send.rs --role backend --as-of 2026-12-01T00:00:00Z --explain | grep -q 'local:rules/retry'
"$binary" -C fixtures/eval eval --cases development.jsonl --compare --format json > target/reports/development.json
"$binary" -C fixtures/eval eval --cases held-out.jsonl --compare --gate --format json > target/reports/held-out.json 2>target/reports/failures.log || {
    cat target/reports/failures.log >&2
    exit 5
}
