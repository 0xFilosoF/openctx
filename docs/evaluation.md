# Evaluation and performance

These measurements describe a synthetic corpus. They do not establish productivity gains or quality on a customer workspace.

## Retrieval

Run from the repository root with a locked build.

```sh
cargo build --locked
(cd fixtures/eval && sha256sum --check held-out.sha256)
./target/debug/openctx -C fixtures/eval eval --cases development.jsonl --compare --format json
./target/debug/openctx -C fixtures/eval eval --cases held-out.jsonl --compare --gate --format json
```

The corpus has 27 synthetic rules across independent ledger, stock and privacy roots. Development has 50 cases. The separate [frozen split](../fixtures/eval/held-out.jsonl) has 12 positive cases, 10 empty controls and two expected failures. Labels remain outside the roots. Keep held-out IDs and outcomes fixed during development. A changed split needs a new revision and review. The two delivery cases demonstrate the JSONL format and are too small for the gate. A [regression test](../tests/cli/operations.rs) also wraps every held-out task in a sentence and applies the same gate.

The evaluator builds one index and applies the same filters, request, explicit requirements and budgets to both strategies. The lexical strategy uses BM25 alone. The full strategy adds exact matches, code paths, role and trust bonuses and a bounded graph hop. The rank metrics use results before fitting. Coverage and exposure inspect delivered evidence. Repeated queries compare actual serialized bytes. Each result includes per-case failures and separate slices for task text, path-only and required-only requests.

### Held-out results

The fixed instant is 2026-12-01T00:00:00Z. The ranking revision is lexical-v2. The full strategy passed the gate.

| Measure | Full | Lexical |
| --- | ---: | ---: |
| Hit@3 | 12/12 | 8/12 |
| MRR@10 | 1.000 | 0.667 |
| Task-text Hit@3 | 8/8 | 7/8 |
| Path-only Hit@3 | 3/3 | 0/3 |
| Mandatory ID coverage | 12/12 | 7/12 |
| Mandatory full text | 12/12 | 7/12 |
| Applied by an agent | 0/0 | 0/0 |
| Forbidden exposures | 0/24 | 0/24 |
| Correct empty responses | 10/10 | 10/10 |
| Within budget | 22/22 | 22/22 |
| Byte identical | 22/22 | 22/22 |

For comparison the gate applies thresholds to the full strategy and blocks any per-case increase in missing mandatory or exposed forbidden IDs. Review other regressions by slice. Standalone strategy mode gates that strategy. A full gate needs at least ten positive and ten negative cases, nonempty denominators, Hit@3 of 85%, MRR@10 of 0.70, negative precision of 90%, complete mandatory coverage, budget integrity and repeatability, and zero forbidden exposures. Expected errors must match. See [the decision](adr/0001-selection.md) for rollback.

### Compatibility

`mandatory_coverage` counts cases with all labeled IDs present. `mandatory_full_coverage` requires the entire text of each such rule. Compare `delivered` and `delivered_full` for individual cases. The CLI has no observation of application, so `applied` is null and `mandatory_application` has denominator zero. Use independent judgement in [trials](trials.md). Since 0.3.0-rc.1 the gate requires both ID and full coverage. See [ADR 0014](adr/0014-delivery-checks.md).

Build the tagged 0.1.2 binary and a pre-refactor binary with path policies in separate checkouts. Save the executables and run the [differential check](../scripts/differential.py) with matching features.

```sh
python3 scripts/differential.py --legacy "$V012" --policies "$BEFORE_REFACTOR"
```

All 151 comparisons matched exactly, including return codes, stderr, citations and trailing newlines. The 145 legacy comparisons include 50 development cases, 24 held-out cases, one golden packet, ten searches and 60 mixed Markdown/JSON packets with punctuation, non-Latin text and tight limits. Six policy comparisons include trust, missing ID, snapshot and budget errors.

## Linux benchmark

```sh
python3 scripts/measure.py
```

The [Rust harness](../benches/retrieval.rs) generates 1,000 files of 4,096 bytes with five deterministic outgoing links per document. The current harness warms the filesystem, then measures 30 new release processes, 30 calls through a persistent MCP server and 30 calls against one prebuilt index. Each call uses the same 12-term task, instant, JSON rendering and 16,384-byte budget. Every result must equal the first packet. The median averages the middle samples and p95 uses nearest rank.

The [raw run](../benches/linux.json) used Linux x86_64, Rust 1.94.0, a Ryzen 7 5800X and NVMe SSD. The host had 64 GiB of RAM. CPU affinity selected four separate cores and the process address-space limit was 8 GiB. This approximates the target machine. A dedicated 8 GiB host and true cold-cache measurements remain untested. The run predates `lexical-v2`.

| Query | Median | p95 | Initial target |
| --- | ---: | ---: | ---: |
| New process, warm filesystem | 273.680 ms | 280.642 ms | Below 500 ms |
| Reused in-memory index | 3.331 ms | 3.417 ms | Below 50 ms |

Peak resident memory reported by Linux wait4 for the benchmark process tree was 46,340 KiB. The in-memory harness reported 45,524 KiB. The engineering target is below 256 MiB. The packet used 16,336 bytes. These measurements exclude compilation.

The [0.2.0 run](../benches/linux-0.2.0.json) used the same harness on
Linux x86_64 with Rust 1.94.0, four logical CPUs on a Ryzen 7 5800X and
the default `lexical-v2` build. Fresh processes on a warm filesystem took
188.845 ms median and 206.168 ms p95. Calls with a reusable index took
3.247 ms median and 3.504 ms p95. Peak process RSS was 38,604 KiB, with
37,248 KiB reported by the index harness. The 16,336-byte packets matched
across runs. These are local observations with no cold-cache measurement.

### 0.3.0-rc.1 and a matched 0.2.0 control

Run `python3 scripts/measure.py` on a quiet machine. For the control, use
commit `39af4fd` and copy only the current `benches/retrieval.rs` over the
old harness. Use separate target directories. Both runs used Linux x86_64,
Rust 1.94.0, four logical CPUs on a Ryzen 7 5800X and an 8 GiB address-space
limit. See the [control samples](../benches/linux-0.2.0-control.json) and
[release candidate samples](../benches/linux-0.3.0-rc.1.json).

| Route | 0.2.0 median | 0.2.0 p95 | RC median | RC p95 |
| --- | ---: | ---: | ---: | ---: |
| CLI process, warm filesystem | 183.116 ms | 190.548 ms | 186.634 ms | 193.784 ms |
| Persistent MCP client | 173.501 ms | 193.333 ms | 179.560 ms | 192.282 ms |
| Reused Rust Workspace | 3.197 ms | 3.855 ms | 3.184 ms | 3.281 ms |

The MCP client initializes once using protocol 2025-11-25 and warms up
with one pack. Timings include stdio, decoding the response and serializing
its structured content. The packet matches the CLI output in each run,
including the final LF (16,336 bytes). Initialization and cold caches are
outside the measurement. Linux wait4 reported peak RSS of 80,840 KiB for
the control and 79,836 KiB for the RC with the server included. The RC
index harness itself reached 37,128 KiB. These peaks cannot be compared
directly with the older run that omitted the server.

Both builds meet the original process, index and memory targets. A single
pair of runs cannot establish a speed change. A persistent transport still
reloads the workspace on every call under [ADR 0006](adr/0006-local-mcp.md).
The filesystem walk reads contents once, then checks metadata again before
indexing. A reused Rust Workspace serves an existing snapshot. Its latency
does not predict client latency. Before caching across tool calls, measure
parsing and traversal separately and test edits, revocations and snapshot
changes. These measurements do not measure model quality or human review.

## Optional offline model study

Use [the pinned local profile and comparison job](semantic.md#offline-job) for multilingual discovery. The separate corpus, threshold and timings do not change the frozen lexical gate. The optional profile exceeds the default installation's memory target.

## Optional agent study

See the [trial runner, scripted results and reporting template](trials.md). Historical client sessions require separate authorization. Evidence delivery, complete delivery and application are separate observations.
