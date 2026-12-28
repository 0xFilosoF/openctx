# When to use OpenCtx

A team asks an agent to reduce delivery latency. A previous incident taught
the team to reuse the original event ID on retries and persist it before the
first send. Neither fact appears in the task. Who will make sure the agent
gets both decisions, even when it knows nothing about the incident?

Use OpenCtx when the cost of missing a known decision justifies maintaining
a rule and checking its delivery. Start with one repeated mistake, an owner,
a file scope and a regression test. Keep ordinary documentation for the rest.

## Choose a tool for each question

| Question | Start with | What still needs work |
| --- | --- | --- |
| How do I work in this checkout? | A short `CLAUDE.md` or `AGENTS.md` with commands and pointers | Check that the selected client reads it. |
| What does this term mean? Why did we decide this? | A glossary and linked architecture decision records, as in [Matt Pocock's skills](https://github.com/mattpocock/skills) | Maintain definitions, rationale and exceptions. |
| Where did someone discuss this incident? | [Funes recall and get](https://github.com/huggingface/funes/blob/v1.15.0/docs/recall.md) over authorized session history | Check whether the recovered advice is still correct and safe to share. |
| Which decisions must accompany an edit to this file? | OpenCtx workspace path policies and required dependencies | Supply the real paths and make the caller handle refusals. |
| Did the change preserve the behavior? | Tests, review and production monitoring | Inspect the actual output and failure modes. |

These tools can share a workflow. A conversation suggests a fix, an ADR
records the decision and an OKF rule cites its source. A glossary may be all
a small team needs. A custom document checker can provide similar controls.
Compare the cost of maintaining it with the cost of adding OpenCtx.

## Start a new knowledge base

Run `openctx init --empty` to curate the first decisions yourself.
The [glossary example](../examples/glossary/) puts `GLOSSARY.md`,
`adr/retry.md` and `adr/identity.md` under `.openctx/knowledge/`.
Its [policy](../examples/glossary/.openctx/config.toml) in `.openctx/config.toml`
requires `local:adr/retry` for edits under `src/outbound/`. The retry ADR
requires the other two files. See the [delivery check](decision-checks.md#when-does-the-glossary-itself-reach-the-agent).

## Keep existing decisions in place

If your team already maintains `docs/adr/`, use that folder as the bundle
root. The ID for `docs/adr/retry.md` is then `local:retry`.
Start with the ADR that already explains the incident. A folder of plain
Markdown needs some preparation. OpenCtx skips files without a nonempty
`type` in YAML frontmatter. Preserve the existing text. For example, add
the following header to `docs/adr/retry.md` after review, and give
`docs/adr/identity.md` its own `type: Decision` and `status: stable`.

```yaml
---
type: Decision
status: stable
x-openctx-requires: ["/identity.md"]
---
```

Run `openctx --bundle docs/adr check --format json`. Review skipped files
and confirm that both decisions are recognized. On a new workspace run
`openctx init --root docs/adr` and append this to `.openctx/config.toml`.
For an existing workspace add a bundle with a unique alias and adjust the
qualified ID below to use it.

```toml
[[policies]]
id = "outbound"
paths = ["src/outbound/**"]
require = ["local:retry"]
```

```sh
openctx add claude --dry-run
openctx add claude
openctx pack --path src/outbound/send.py --expect-policy outbound --format json --explain
```

Check `requirements.matches.outbound` and the full texts of `local:retry`
and `local:identity`. Both should be required, even if neither has a path
hint. This example uses the default trust level. A stricter workspace
requires real review metadata. If you cannot change the ADRs, keep a short
reviewed rule in a separate bundle and cite the source. Review that rule
when the decision changes. A link alone cannot guarantee synchronization.

## What the pytest experiment showed

On pytest 8.4.2 (commit `bfae4224`) the task was to export phase durations
to CSV. An experimental team decision required the file even with
`--no-summary` or `-p no:terminal`. The ADR and OKF rule had identical
bodies. The short task omitted both modes. We scored the first submitted
patch against 12 ordinary behaviors, two team checks, selected upstream
tests, new tests that failed on the old code and a documentation check.

| Input | Both team checks | Full acceptance |
| --- | ---: | ---: |
| Short project instructions | 1/3 | 1/3 |
| Glossary and linked ADR | 3/3 | 2/3 |
| OpenCtx with a prepared rule | 3/3 | 2/3 |

These are the final rc.2 pilot results on one feature, with two Luna runs
and one Astra run per input in isolated Codex CLI worktrees. No Claude Code
model was measured here. An earlier pilot gave OpenCtx 3/3 and the ADR 1/3.
That advantage did not repeat. A solution can honor both special modes and
still ignore a duration threshold. Track first-pass acceptance separately
from delivery. Repeat on your own tasks before changing the team workflow.

## Check the difference in a minute

From a source checkout, run the [synthetic example](../scripts/prove_delivery.py)
with Python 3 and a local build. The example creates and removes a temporary
project. No model, account or real review records are needed.

```sh
cargo build --locked
python3 scripts/prove_delivery.py --binary target/debug/openctx
```

The task is `Reduce latency`. The rules have no path hints. The project
owner configured a policy for `src/delivery/**` that requires the retry rule.
That rule requires the identity rule. The example holds time fixed.

| Input or change | Expected observation |
| --- | --- |
| Task alone | A valid empty result. No scope was supplied. |
| Add `src/delivery/send.rs` | Two complete required rules, source lines, hashes and reasons. |
| Repeat with the returned snapshot | Equal JSON values. |
| Allow one item or only 512 bytes | Exit 4. No partial evidence on stdout. |
| Delete the prerequisite | Exit 4 at delivery and exit 5 on `check --strict`. |
| Make it a draft, let it expire or lower its review level | Exit 4 at delivery. |
| Edit its text and reuse the previous snapshot | Exit 6. Refresh and review the new packet. |

The distinction is measurable. A lookup can return the retry text successfully
while the prerequisite is missing. Here the caller can detect the gap before
sending anything. The example checks the configured CLI behavior. It cannot
show that an agent obeys a rule or that the change saves money.

## Put one decision to work

New workspaces default to `.openctx/config.toml` and `.openctx/knowledge/`.
Existing `openctx.toml` files remain supported. Keep just one configuration.

1. **Find evidence.** Preview `openctx init --dry-run --format json`. On a
   fresh project run `openctx init`, inspect the reported Git revision and
   truncation, then use `openctx init --path FILE` for a missed module.
   Authorized local authors can inspect each draft with `openctx get ID --original`. Collection
   produces up to twelve draft references. A normal packet may still be empty.
   Use `init --empty` to curate from scratch. For [existing OKF](workflow.md#existing-okf)
   try `openctx --bundle DIR check --format json` and adopt it with
   `openctx init --root DIR`. Check the actual IDs and `path_mapped` count.
2. **Ask a writer for one draft.** Give it the affected path, observed
   failure and a source. Ask it to preserve the difference between observed
   behavior and a new team decision. Give it only the necessary file access.
   The MCP tools read evidence. Writers edit Markdown through the host.
   Use the [authoring guide](../skills/openctx-author/SKILL.md) and review
   with `openctx pack --allow-drafts --require ID`. Check the cited test and
   history. Compare a change with its parent and check later revisions. Update an existing rule when possible.
3. **Review and scope.** The owner approves the text, sets `status: stable`
   and records genuine confirmation if required. Stable alone does not grant
   human review. Review metadata is a claim supplied by the bundle. Protect
   changes to rules and configuration. Give the retry rule
   `x-openctx-requires: ["/rules/identity.md"]`. Once both reviews exist,
   append this policy to the workspace configuration.

```toml
[[policies]]
id = "delivery"
paths = ["src/delivery/**"]
require = ["local:rules/retry"]
min_trust = "human-reviewed"
```

4. **Deliver before editing.** Let the host build a packet from the planned
   paths. For a known scope this also works with a model that has no tools.
   For discovery, `openctx add claude` can make local lookups available.
   A client may skip a lookup. Do not rely on voluntary use for mandatory work.

```sh
openctx check --strict
openctx pack --task 'Reduce latency' --path src/delivery/send.rs \
  --expect-policy delivery --max-bytes 8192 --format json --explain
```

5. **Verify the handoff.** Stop on failure. For this change, expect the
   delivery policy in `requirements.matches` and both IDs with `required: true`
   and `excerpt: false`. Check the audience and send the relevant evidence.
   Keep the code revision, `as_of`, `snapshot_id` and cited IDs. Use
   `--as-of` and `--expect-snapshot` for [another session](workflow.md).
   A snapshot identifies knowledge. Pin code separately. For current
   eligibility use the current time.
6. **Verify the change.** In trusted CI check the actual diff against the
   intended policy. Use `pack --base REV --head HEAD` for committed changes.
   Include uncommitted paths explicitly during development. Use
   `--expect-policy delivery` for this worker. In a batch, one matching
   path is enough. Check each destination separately after a move.
   A `--bundle` override bypasses workspace policies. Keep
   review-only overrides out of this check. Test a retry after a failed
   send and assert both attempts use the persisted ID. Record exceptions,
   review time and rework. Retire obsolete decisions.

## Decide whether to expand

Compare short instructions alone, linked docs and OpenCtx using the same
decision text, tasks, revisions, models and time limits. If session recall
is relevant, measure that integration separately. Check whether each tool
actually ran. Repeat in fresh sessions, vary the order and include tasks
where no rule applies. Freeze acceptance tests before examining patches.

| Measure | Count |
| --- | --- |
| Delivery | Required texts received in full before the first edit, missed decisions, unrelated text, incorrect refusals |
| Outcome | Accepted on first attempt, independent edge cases passed, violations missed in review |
| Work | All attempts, retries, elapsed time, review minutes and maintenance of rules |
| Cost per accepted change | All model charges plus authoring, review and rework costs divided by accepted changes over the same period |

Start with the fraction of changes accepted on the first attempt. Report
two outcomes for each client. Did the patch meet the original request?
Did it also preserve every applicable team decision? Check both against
frozen tests. A rule can fix a rare failure while the change breaks a
default case. Extra correct evidence does not lower either score.

For example, consider a team that exports a report for CI. The team
requires the file even when console output is disabled. Compare patches
with and without that decision. Check the actual file and exit code with
the console disabled, then repeat with default settings, an explicit
filter and a failing job. Identify rules delivered but ignored separately
from rules that never reached the agent. If both tools deliver the same
decision and both patches pass, record a tie.

If cost matters, count cached input, uncached input and output at their respective prices.
Track the whole session separately from packet bytes. A smaller response
can still trigger more exploration. Replace a stronger model only after the
faster model clears the same independent checks. Expand when you can reproduce a
quality gain on more tasks or when a required delivery check justifies
the setup. If docs do as well and no delivery check is needed, keep the docs.

See [retrieval evaluation](evaluation.md) for controlled measurements and
[agent trials](trials.md) for the distinction between delivery and use.
