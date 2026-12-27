# Local multilingual discovery

Start with ordinary `search` and `pack`. They need no model. Choose semantic discovery when the task and the rule may use different vocabulary or languages. It can miss relevant evidence. Use known IDs or path policies for mandatory rules.

## Provision a local profile

Use Linux x86-64 glibc and the [pinned E5 files and runtime](adr/0012-semantic.md#pinned-inputs). Keep verified assets outside the project in a trusted, read-only location. Place `sentencepiece.bpe.model` and `onnx/model.onnx` under the model directory. Provide the library separately through the host environment. No CLI command or build script fetches them.

```sh
cargo install --path . --locked --features semantic
export OPENCTX_MODEL_DIR=/opt/models/multilingual-e5-small
export OPENCTX_ORT_DYLIB=/opt/onnxruntime/libonnxruntime.so.1.31.0
openctx index build --model-dir "$OPENCTX_MODEL_DIR" --format json
openctx search "How do I avoid a duplicate delivery?" --retrieval semantic --explain
openctx pack --task "How should I resend an event?" --retrieval semantic --format json
```

With the [synthetic workspace](../fixtures/semantic), a French question about scanning a pallet finds an English receiving rule. Compare both routes with the same scope and clock.

```sh
openctx -C fixtures/semantic index build --model-dir "$OPENCTX_MODEL_DIR"
openctx -C fixtures/semantic search "Quel numéro faut-il scanner sur chaque palette reçue ?" --only local --as-of 2026-12-01T00:00:00Z
openctx -C fixtures/semantic search "Quel numéro faut-il scanner sur chaque palette reçue ?" --only local --as-of 2026-12-01T00:00:00Z --retrieval semantic --explain
```

The first search is empty. The second returns `local:pallet`. Low similarity can return an empty result even with a valid index. Use `--require-match` for exit 4 in that case.

## Fallback for an empty lexical search

```sh
openctx pack --task "How should I resend an event?" --retrieval fallback --explain
openctx search "How do I avoid a duplicate delivery?" --retrieval fallback --require-match --format json
```

An eligible exact, path or text match keeps the lexical order. Even one weak matching word suppresses vector discovery. A mandatory rule counts only if it also matched independently. Text without a direct match allows one vector attempt for optional evidence. No text means no attempt. Mandatory groups, links and packet limits still apply. The mode cannot retry a failed snapshot, requirement or budget with looser policy.

An unavailable provider leaves the lexical outcome in place with `retrieval.degraded_reason`. In a default build this can be `feature_disabled`. Missing or changed caches report `index_missing` or `index_stale`. With `--require-match`, an empty answer produces exit 4 and `error.v1` carries the route in `details.retrieval`. A successful vector query below threshold has no degradation reason. It may deliver only mandatory evidence or an empty result.

## Contracts and boundaries

Omit the mode to keep [v1](../schemas/v1) inputs and outputs. A CLI mode flag opts into v2. In [request.v2](../schemas/v2/request.v2.json), provide `retrieval` explicitly. The flag may override a valid request. Use `lexical` to request the existing order with route metadata. [search.v2](../schemas/v2/search.v2.json) and [packet.v2](../schemas/v2/packet.v2.json) report the mode and route. An actual vector query also records the provider fingerprint and threshold revision, including on an empty result. The [index report](../schemas/v1/index.v1.json) names the complete profile.

Exact identifiers and matching paths stay on the lexical route. Resolve required groups first. Explicit semantic text discovery uses cosine instead of BM25. An item's `semantic` field has the similarity in millionths, half-open UTF-8 body offsets and inclusive file lines of its best passage. The citation for the delivered text can be larger. Treat an excerpt as incomplete and fetch the full rule before relying on it. Packet budgets include route metadata, citations, explanation and final LF. Repeatability is limited to the pinned runtime and model. Keep lexical retrieval for cross-machine comparisons.

The index covers the configured authorized roots. Keep separate workspaces per principal. Treat embeddings and cached asset paths as confidential. Scope, trust, draft and freshness eligibility apply before selecting results. Audit mode retains the existing in-scope status override. Reopen an in-process Workspace after any change. An open Workspace deliberately represents one snapshot and reuses a loaded model.

The disposable file is `$XDG_CACHE_HOME/openctx/<workspace-hash>.e5`, defaulting to `$HOME/.cache/openctx/`. Use an absolute cache base outside the project. Its parent must exist. The owned directory needs mode 0700 and the regular single-link file needs 0600. A build writes a temporary file then replaces one index atomically. The manifest binds the canonical workspace path, snapshot, source digest, model directory, profile, preprocessing and index version. Rebuild after edits, removals, policy changes or profile upgrades. Deleting the cache has no effect on lexical retrieval. A workspace rename requires a new index.

If explicit semantic discovery cannot run, exit 2 with `SEMANTIC_UNAVAILABLE` gives the next step. Inspect `details.reason` in JSON. Check `openctx version --format json` for the feature, verify the mounted assets and rebuild the index. The runtime path comes only from the host. A workspace cannot select a dynamic library. Never enable a library supplied by an untrusted checkout. The profile limits builds to 8,192 passages. Exceeding that limit fails before replacing the previous cache.

## Offline job

With locked dependencies cached, run `scripts/semantic-offline.sh` from the checkout in an isolated Linux job with both variables above set. It reproduces calibration and runs a separate [synthetic comparison](../scripts/semantic.py) on an isolated copy. Ordinary CI uses a deterministic encoder and checks the case hashes. The job checks repeated packet and index bytes, validates contracts, simulates a failed rebuild and requires a stale-index error after deletion. It uses no agent account. No raw tasks or model assets belong in the crate.

Initial Linux x86-64 release run with the pinned CPU profile, 14 concepts and 15 passages. The same 30 cases used a five-item, 8,192-byte limit, one authorized alias and a fixed clock. Each case had one expected ID or was an empty control. Mandatory totals count obligations across cases. Top one refers to the first delivered ID. Results measure evidence delivery only.

| Mode | First ID | Expected ID in full | Mandatory in full | Forbidden cases | False positives |
| --- | --- | --- | --- | --- | --- |
| Default | 10/22 | 11/22 | 6/6 | 0/30 | 1/8 |
| Semantic | 10/22 | 10/22 | 6/6 | 0/30 | 0/8 |
| Fallback | 12/22 | 13/22 | 6/6 | 0/30 | 1/8 |

The private index used 24,178 bytes with the measured asset path. The build took 1.60 s. Three fresh semantic searches had median 1.48 s and p95 1.49 s including startup. Warm measurements used 90 packets per mode from a reused workspace. The lexical median was 17 microseconds. Semantic had median 4.76 ms and p95 6.05 ms, with 27 model queries per 30 cases. Fallback had median 4.40 ms and p95 5.89 ms, with 17 model queries per 30 cases. The peak child RSS was 1,335,412 KiB. These are local observations. The threshold is deliberately conservative. It missed the Russian retry paraphrase. The model found the Chinese checkout and French receiving rules that lexical retrieval missed. Fallback retained the lexical false positive on the eclipse question. No weak lexical result blocked a full target that semantic mode would have delivered here. See [the decision](adr/0013-fallback.md) and [the separate delivery trial](trials.md#optional-fallback-arm). No human acceptance, review time or monetary cost was observed.
