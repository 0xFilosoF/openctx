# Can an agent apply the team's decisions?

We tested two questions separately. Can the agent produce a correct change
on its first attempt? Can the host detect missing evidence before editing?

## First attempts

Two models (GPT-6 Luna and GPT-6.3 Astra) each attempted four small Python
tasks in three conditions. Each session used its own worktree. The task,
hidden checks and acceptance rule were fixed before generation. The run
used Codex CLI 0.180.0 at medium effort, shuffled with seed 817. No retries
or feedback from the grader. The score counts passing implementations.

| Context | Luna behavior | Astra behavior | Behavior total | Also only the requested file |
| --- | ---: | ---: | ---: | ---: |
| Short project instructions | 2/4 | 2/4 | 4/8 | 2/8 |
| Same instructions plus linked glossary and ADRs | 4/4 | 4/4 | 8/8 | 8/8 |
| Same docs plus a packet before editing | 4/4 | 4/4 | 8/8 | 8/8 |

The [glossary](../fixtures/decisions/GLOSSARY.md) links eight ADRs. Both
documented conditions used the same pointer and the same Markdown files.
In the last condition the host also ran `pack` with the destination path and
expected policy before the first edit. It supplied the two relevant full
texts for each protected path. The labels control received no extra text.
The pilot used the legacy config location and a prerelease binary. The
fixture here keeps the same configuration in `.openctx/config.toml` and
reads the original `docs/adr/` in place.

- Both models implemented retry identity across restarts in every condition.
- Without the docs both missed the inclusive 5 ms threshold for the CI file.
  Both left the ticket retention task unimplemented. The prompt omitted
  the team's retention periods and hold rules.
- Both passed the unrelated labels control in every condition. Two otherwise
  correct Luna runs with short instructions created Python bytecode files.
  The original single-file rule counted those as failures.

The [individual checks](../benches/decision-attempts.json) show functional
and rule outcomes separately. A null rule score denotes the control.
This small synthetic trial found **no accuracy gain over linked docs**.
One attempt per cell cannot establish general model rankings or predict
performance in a large repository. It did not measure Claude Code, MCP,
automatic knowledge collection, latency or savings. See the [pytest change
in a real repository](business-use.md) for a separate, smaller comparison.

## Reproduce the delivery and failure checks

From the repository root, run

```sh
cargo build --locked
target/debug/openctx -C fixtures/decisions pack --path src/outbound/send.py --expect-policy outbound --format json --explain
python3 scripts/check_decisions.py --binary target/debug/openctx
```

The offline script uses a temporary copy and a fixed clock. It compares
the policy, cited paths, IDs and complete bodies with the source files.
It also checks an empty result outside all scopes. For each of three
protected paths it expects eight refusals with no packet.

| Fault | What enforces the refusal |
| --- | --- |
| Missing dependency, draft, expired decision | Ordinary required delivery |
| Too few items for the pair | Complete group budget |
| Insufficient review | Explicit human review minimum |
| Changed decision | Previously pinned snapshot |
| Moved destination or renamed policy | Explicit expected policy |

All 24 fault cases failed closed. In the move control, asking for the same
ADR explicitly still succeeds with `--require-match`. Adding
`--expect-policy` catches the lost coverage. See [the scope and limits of
this assertion](adr/0020-expected-policy.md). This test exercises the CLI
without a model. It cannot certify the implementation.

## Does first setup find useful history?

In a fresh full checkout of [pytest 8.4.2](https://github.com/pytest-dev/pytest/tree/bfae4224fd554d3d7f2c277a4cc092b6ec6af3ae)
we tried a module missing from the first twelve references. To repeat the
check in a disposable copy with 0.3.0 on PATH, run

```sh
openctx init --format json
openctx init --path src/_pytest/cacheprovider.py --dry-run --format json
openctx init --path src/_pytest/cacheprovider.py --format json
openctx init --path src/_pytest/cacheprovider.py --format json
```

The bounded scan examined 1,000 commits. The scoped run added the module
and `testing/test_cacheprovider.py`, preserved two existing records and
added nothing on repeat. Inspect the test record with `get ID --original`
as an authorized local reviewer. Its link should identify the
[cache permissions fix](https://github.com/pytest-dev/pytest/commit/3a64c47f1f713fbc154d04960fe8382ecf94bdc4).
An earlier build linked a later formatting change and added four extra
test files. The [selection rule](adr/0019-scoped-collection.md) now uses
the size of each joint change. Check the cited patch and subsequent history.
This is one regression case. The smallest commit can still be incidental.

The new records are drafts in `.openctx/knowledge/review/`.
No approved rule is available at this stage.
A reviewer still needs to decide what behavior to require and for which
paths. Ordinary delivery correctly stays empty in this checkout.

## When does the glossary itself reach the agent?

The coding trial used the glossary as a navigation aid. A separate
[example](../examples/glossary/) requires the definitions themselves.
Its `.openctx/config.toml` selects `.openctx/knowledge/`, which contains
`GLOSSARY.md` and both files in `adr/`.
Run `python3 scripts/check_glossary.py --binary target/debug/openctx`
to exercise it on a temporary copy.

| Reference from the retry ADR | Required documents |
| --- | --- |
| Markdown link to a plain glossary | Retry and identity ADRs |
| Same link after adding OKF frontmatter | Retry and identity ADRs |
| Glossary listed in `x-openctx-requires` | Both ADRs and the full glossary |

The third lookup includes the billing term too. Required delivery works at
document granularity. For a larger vocabulary, put each critical definition
in a separate OKF document and require its path. Keep a glossary index for
people. Missing or draft glossary content blocks delivery. A previously
pinned snapshot catches an edit to a valid definition.

Changing the definition to require a new business ID on every retry still
passed `check --strict` in 0.3.0. That contradicts the recovery decision.
The snapshot can detect a change but cannot decide which statement is true.
A restart test should prove the stored event ID wins over a fresh proposal.
