#!/bin/sh
set -eu
for file in scripts/*.sh
do
    sh -n "$file"
done
python3 scripts/docs.py
mkdir -p target/reports
(cd fixtures/eval && sha256sum --check held-out.sha256)
(cd fixtures/semantic && sha256sum --check cases.sha256)
binary="$PWD/target/debug/openctx"
python3 scripts/prove_delivery.py --binary "$binary" > target/reports/delivery-proof.json
"$binary" -C examples/delivery check --strict
"$binary" -C examples/delivery pack --request request.v1.json > target/reports/delivery.json
cmp tests/golden/delivery.json target/reports/delivery.json
"$binary" -C examples/delivery pack --path src/delivery/send.rs --role backend --as-of 2026-12-01T00:00:00Z --explain | grep -q 'local:rules/retry'
"$binary" -C fixtures/eval eval --cases development.jsonl --compare --format json > target/reports/development.json
"$binary" -C fixtures/eval eval --cases held-out.jsonl --compare --gate --format json > target/reports/held-out.json 2>target/reports/failures.log || {
    cat target/reports/failures.log >&2
    exit 5
}
python3 scripts/test_trials.py
python3 scripts/trials.py > target/reports/trials.json
python3 scripts/trial_quality.py target/reports/trials.json > target/reports/trial-quality.json
python3 scripts/check_glossary.py --binary "$binary" > target/reports/glossary.json
python3 scripts/check_decisions.py --binary "$binary" > target/reports/decisions.json
cargo run --locked --example validate -- target/reports/delivery.json target/reports/development.json target/reports/held-out.json target/reports/trials.json
scripts/check-proposal.sh
"$binary" -C fixtures/wiki check --strict --as-of 2026-12-01T00:00:00Z
"$binary" -C fixtures/wiki wiki plan --permissions permissions.toml --as-of 2026-12-01T00:00:00Z --format json > target/reports/wiki-plan.json
"$binary" -C fixtures/wiki wiki draft --page delivery-retries --locale en --permissions permissions.toml --as-of 2026-12-01T00:00:00Z --format json > target/reports/wiki-draft.json
"$binary" -C fixtures/wiki wiki validate --draft "$PWD/target/reports/wiki-draft.json" --permissions permissions.toml --as-of 2026-12-01T00:00:00Z --format json > target/reports/wiki-validation.json
cargo run --locked --example validate -- target/reports/wiki-plan.json target/reports/wiki-draft.json target/reports/wiki-validation.json
python3 scripts/test_wiki.py
cargo run --locked --example validate -- target/reports/wiki-absent.json target/reports/wiki-update.json target/reports/wiki-live.json target/reports/wiki-render.json target/reports/wiki-baseline.json
