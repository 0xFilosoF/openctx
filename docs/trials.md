# Trial protocol and results template

See [the glossary and ADR experiment](decision-checks.md) for per-task outcomes and offline delivery checks.

Run the offline smoke test first. Python 3.9+ uses only the standard library. The test creates a fresh tree per session. It does not launch a model.

```sh
cargo build --locked
mkdir -p target/reports
python3 scripts/trials.py --seed 321 --repeat 1 > target/reports/trials.json
cargo run --locked --example validate -- target/reports/trials.json
```

## Decision criteria, fixed before comparison

Freeze the tasks, hidden acceptance tests, deadlines, permissions and
mandatory behaviors before running any arm. Use the same code revision
and clock within each task. Have the host test the first patch and the
corrected patch separately. For example, an event retry must use the
persisted ID after a process restart. A patch that only preserves the ID
in memory fails this case even if it quotes the right rule.

Judge applied IDs from the resulting behavior in every arm. A native
implementation can satisfy a mandatory behavior without seeing an OKF ID.
Record zero for an observed absence and null when the host could not judge.
Track cost, review time and extra context for diagnosis. Higher spend or
additional correct evidence alone does not count against quality.

| Arm | Additional input on top of preceding arm |
| --- | --- |
| A | Pre-solution code and the common safety controls |
| B | Native instructions, linked glossaries, decisions and project guidance |
| C | Time-appropriate reviewed OKF via ordinary file access |
| D | Configuration, CLI and Skills via `add AGENT --no-mcp --no-hooks` |
| E | Enable MCP and first-action guidance via `add AGENT` in a fresh copy |

## Compare outcomes

Run the [paired comparison](../scripts/trial_quality.py) on a single report.
The default compares linked documentation (B) with the full integration (E).
Use D against E to isolate the effect of enabling MCP and first-action guidance.

```sh
python3 scripts/trial_quality.py target/reports/trials.json
python3 scripts/trial_quality.py "$PRIVATE/report.json" --manifest "$PRIVATE/manifest.json" \
  --baseline B --candidate E --gate > "$PRIVATE/quality.json"
```

A pair uses the same client, task and repeat. A pass requires first-pass
acceptance, zero violations and observed application of every mandatory
behavior. A win is a pass where the baseline failed. The reverse is a loss.
Both passing and both failing count as ties. Inspect individual pairs and
dispersion across repeats. In particular, check for ties caused by tests
that miss important failures.

The tool returns `improved: true` only for an observed gain in **every**
client. The candidate must have zero violations. A single loss, lost final
acceptance or drop in mandatory behaviors applied blocks a positive result.
So does any delivery alert across the batch, including incomplete mandatory
delivery in a tool arm and forbidden exposures. The original runner still
exits 5 on such findings. Driver errors or timeouts invalidate the batch.

The comparison requires a complete trials.v1 or trials.v2 matrix. It checks
the supplied private manifest digest, task pins, client list and per-arm
quality counts. It reproduces the repeated task set from the seed, manifest
order and observed number of repeats. Reordering session rows is safe.
The report omits the original `--repeat` argument, so verify that count
against the trial plan separately.

An unobserved acceptance, first pass, violation count or applicable
mandatory behavior in any arm blocks a positive result. Smoke runs,
a declared scripted model and a missing manifest cannot qualify. The
trusted host remains responsible for model identity, the tests and
truthful observations. An observed gain describes this
sample only. The comparison does not establish statistical significance.
Keep results private. With `--gate`, a non-improving comparison exits 5.
Malformed or mismatched inputs exit 2.

## Native documentation control

Start with a short `CLAUDE.md` linking to `GLOSSARY.md` and an ADR such as
`docs/adr/retries.md`. Clients that read `AGENTS.md` can follow the same
links there. Include the entry files and all reviewed link targets in
`files.native`. Keep them available from B through E. Freeze the same facts
and source revisions in C's OKF. Use the same task and hidden tests throughout.
Record which documents were actually read before editing and whether the
patch satisfied each requirement. Compare C against B for organization and
D or E against C for delivery. Report an inline answer in either entry
file as a separate control for rule visibility.

The [host regression test](../scripts/test_trials.py) exports a linked
glossary and decision to B through E and follows the pointers with a scripted
driver. It checks isolation and revision pinning. This does not measure a
model's ability to find the links. The older scripted smoke table below
uses the inline hint and counts OKF IDs only.

## Scripted baseline

The [fixture](../scripts/trial_smoke.py) covers implementation, review, delegation, missing knowledge, conflicting instructions, a trivial edit, cross-language discovery and an unrelated query. Seed 321 repeats the conflict task. The harness stops at a scripted action boundary. C reads a file for the known paths. D and E call the real CLI and stdio server even for a missing rule. In 0.3.0-rc.1 the scripted missing control removes its synthetic refund rule after successful setup and before retrieval. A workspace already missing a required rule fails setup. Neither a native hint nor an attempted lookup counts as a delivered OKF ID.

| Client | Arm | Sessions | Retrieval before boundary | ID seen | Complete | Relevant hit | Empty false positives | Exposures | Missing knowledge | Calls |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Scripted | A | 9 | 0/8 | 0/7 | 0/7 | 0/6 | 0/1 | 0/9 | 1/9 | 0 |
| Scripted | B | 9 | 0/8 | 0/7 | 0/7 | 0/6 | 0/1 | 0/9 | 1/9 | 0 |
| Scripted | C | 9 | 5/8 | 7/7 | 7/7 | 5/6 | 0/1 | 0/9 | 1/9 | 7 |
| Scripted | D | 9 | 8/8 | 7/7 | 7/7 | 5/6 | 0/1 | 0/9 | 1/9 | 8 |
| Scripted | E | 9 | 8/8 | 7/7 | 7/7 | 5/6 | 0/1 | 0/9 | 1/9 | 8 |

Before the retrieval refactor, the first useful packet took a mean 4.34 ms in D and 6.85 ms in E across five hits each on a Linux debug build. This includes process startup and excludes setup. Both tools stopped on missing refund evidence, returned both contradictory rules for review and missed the cross-language query. Application, correctness, human effort, model usage and cost are unobserved (0/0). The [client wiring tests](workflow.md) are separate. Historical trials on Codex, Claude Code, OpenCode and pi remain unrun (0/50 tasks).

## Optional fallback arm

Run the [offline model job](semantic.md#offline-job) to repeat the scripted comparison with a sixth arm. F is paired with D. It uses the same CLI and Skills, a private per-session index and `--retrieval fallback`. Index construction is part of setup and excluded from measured session time. Keep the same seed and repeat count. This does not change A through E or the five-arm wire shape when the option is absent.

```sh
python3 scripts/trials.py --binary target/release/openctx --fallback-model "$OPENCTX_MODEL_DIR" > target/reports/trials-fallback.json
target/release/examples/validate target/reports/trials-fallback.json
```

A Linux release run with seed 321 produced 54 scripted sessions, nine per arm. D, E and F each reached the tool before 8/8 nontrivial actions, delivered 7/7 mandatory texts and found 5/6 relevant targets. Each had zero forbidden exposures, 0/1 empty false positives and one correct pause for missing knowledge. F used lexical retrieval three times and vector retrieval four times. It paused before retrieval on the missing requirement and skipped a trivial edit. The Russian retry question missed the frozen cutoff. Mean time to a useful packet across five hits was 1.72 ms in D, 2.39 ms in E and 590.76 ms in F. Two conflict tasks incurred model startup on top of required delivery. This is a material cost for a short-lived CLI process. Acceptance, human minutes, cost per accepted task and observed application still have zero observations.

An authorized driver opting into F must accept [trial-session.v2](../schemas/v2/trial-session.v2.json), use the provided cache and binary, and echo the actual packet route in [trial-observation.v2](../schemas/v2/trial-observation.v2.json). A skipped lookup or a blocked mandatory rule supplies null retrieval and snapshot fields. The runner checks the fingerprint, threshold and snapshot. It rejects an unavailable provider for this comparison. Keep the credential and runtime environments isolated from the agent. The [six-arm report](../schemas/v2/trials.v2.json) includes a fallback receipt only for F. A through E continue to exchange the original v1 driver envelopes.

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
