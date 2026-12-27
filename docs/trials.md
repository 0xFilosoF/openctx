# Trial protocol and results template

Run the offline smoke test first. Python 3.9+ uses only the standard library. The test creates a fresh tree per session. It does not launch a model.

```sh
cargo build --locked
mkdir -p target/reports
python3 scripts/trials.py --seed 321 --repeat 1 > target/reports/trials.json
cargo run --locked --example validate -- target/reports/trials.json
```

## Decision criteria, fixed before comparison

Use the same inputs and deadlines for each arm. Pair by task, client and repetition. Compare first-pass acceptance and violations first, then correction rounds, human minutes, calls, latency, tokens and total spend divided by accepted changes. Expand only if first-pass acceptance rises with no added violations or false positives and no higher median review time or cost per accepted change. Require a completed study and report dispersion across repeats. A scripted run cannot qualify. Stop on any new missing mandatory rule or forbidden exposure. Inspect the affected IDs and each task before expanding, even if aggregate coverage improved. The runner emits the report and exits 5 on such findings or incomplete mandatory delivery in a tool arm. Driver errors or timeouts invalidate the batch.

| Arm | Additional input on top of preceding arm |
| --- | --- |
| A | Pre-solution code and the common safety controls |
| B | Native instructions and path rules |
| C | Time-appropriate reviewed OKF via ordinary file access |
| D | Configuration, CLI and Skills via `add AGENT --no-mcp --no-hooks` |
| E | Enable MCP and first-action guidance via `add AGENT` in a fresh copy |

## Scripted baseline

The [fixture](../scripts/trial_smoke.py) covers implementation, review, delegation, missing knowledge, conflicting instructions, a trivial edit, cross-language discovery and an unrelated query. Seed 321 repeats the conflict task. The harness stops at a scripted action boundary. C reads a file for the known paths. D and E call the real CLI and stdio server even for a missing rule. Neither a native hint nor an attempted lookup counts as a delivered OKF ID.

| Client | Arm | Sessions | Retrieval before boundary | ID seen | Complete | Relevant hit | Empty false positives | Exposures | Missing knowledge | Calls |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Scripted | A | 9 | 0/8 | 0/7 | 0/7 | 0/6 | 0/1 | 0/9 | 1/9 | 0 |
| Scripted | B | 9 | 0/8 | 0/7 | 0/7 | 0/6 | 0/1 | 0/9 | 1/9 | 0 |
| Scripted | C | 9 | 5/8 | 7/7 | 7/7 | 5/6 | 0/1 | 0/9 | 1/9 | 7 |
| Scripted | D | 9 | 8/8 | 7/7 | 7/7 | 5/6 | 0/1 | 0/9 | 1/9 | 8 |
| Scripted | E | 9 | 8/8 | 7/7 | 7/7 | 5/6 | 0/1 | 0/9 | 1/9 | 8 |

Before the retrieval refactor, the first useful packet took a mean 4.34 ms in D and 6.85 ms in E across five hits each on a Linux debug build. This includes process startup and excludes setup. Both tools stopped on missing refund evidence, returned both contradictory rules for review and missed the cross-language query. Application, correctness, human effort, model usage and cost are unobserved (0/0). The [client wiring tests](workflow.md) are separate. Historical trials on Codex, Claude Code, OpenCode and pi remain unrun (0/50 tasks).

## Private study

Prepare a private [manifest](../schemas/v1/trial-manifest.v1.json) and trusted executable driver outside the checkout. Use 50 authorized historical tasks and a fixed subset of repeats. Pin exact client versions in `clients[].name`. Record the model revision, safety policy, permissions, hidden test revision and time limit in `controls`. Each task names a full pre-solution commit in the local repository, a fixed evaluation time and disjoint, reviewed lists of regular files in `files.code`, `native`, `knowledge` and `config`. Audit these lists for future notes, completed patches, optional guidance in code, client settings and session data. Use the same frozen labels and tests for each arm. A missing-knowledge control has no deliverable mandatory IDs. Keep all private artifacts outside CI uploads.

```sh
umask 077
cargo run --locked --example validate -- "$PRIVATE/manifest.json"
python3 scripts/trials.py --manifest "$PRIVATE/manifest.json" --driver "$PRIVATE/host" \
  --repeat 10 --seed 321 > "$PRIVATE/report.json"
```

The runner exports Git blobs without history or checkout filters and sends one [session](../schemas/v1/trial-session.v1.json) on the trusted driver's stdin. The driver runs in that tree. It must create a new isolated client profile, enforce permissions and cancellation on all child processes, expose only this tree and authorized tools, set the shared evaluation time, hide controls and tests, then independently score the first attempt and corrections. A temporary directory alone provides no process isolation. Keep secrets and transcripts at the host. Return only a [trial observation](../schemas/v1/trial-observation.v1.json) on stdout. Count all evidence seen, including file tools, and full texts separately. Judge applied IDs from the work itself. Count a correct pause separately from a rule violation. Classify failed work as missing knowledge, missed retrieval, ignored evidence or implementation error. Measure time from session start. Use null for unmeasured fields and a single currency for all sessions.

The [report](../schemas/v1/trials.v1.json) contains individual rows and per-client totals. Pairs are [sum, observed denominator], including continuous metrics. Applied, seen and full use mandatory IDs as the denominator. Other pairs count observed sessions. Keep private IDs and code revisions private.

## Blank results record

Record date, host, client/version, model, input and binary digests, seed, controls, setup steps, repeats and skipped environments. Copy one row per client and arm. Report counts with denominators and median/p95 for durations.

| Client and arm | Tasks | Before action | ID / full / applied | Violations | First pass | Corrections | Missing / missed / ignored / error | Exposures |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Pending | 0 | – | – | – | – | – | – | – |

| Client and arm | Useful packet ms | Session ms | Calls | Tokens in / out | Cost per acceptance | Review minutes | Decision and investigation |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Pending | – | – | – | – | – | – | Unrun |
