#!/bin/sh
# Explicit contributor job for a Linux x86-64 glibc machine with local dependencies.
set -eu
: "${OPENCTX_MODEL_DIR:?Set OPENCTX_MODEL_DIR to the provisioned E5 directory}"
: "${OPENCTX_ORT_DYLIB:?Set OPENCTX_ORT_DYLIB to the pinned runtime library}"
export CARGO_NET_OFFLINE=true
release="${CARGO_TARGET_DIR:-target}/release"
cargo test --locked --features semantic --lib calibrate_e5 -- --ignored --nocapture >&2
cargo build --locked --release --features semantic --bin openctx --example semantic_batch --example validate
python3 scripts/semantic.py --release "$release" --model-dir "$OPENCTX_MODEL_DIR"
mkdir -p target/reports
python3 scripts/trials.py --binary "$release/openctx" --fallback-model "$OPENCTX_MODEL_DIR" > target/reports/trials-fallback.json
"$release/examples/validate" target/reports/trials-fallback.json
