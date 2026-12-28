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
fixture here keeps the same configuration in `.openctx/config.toml`.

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
