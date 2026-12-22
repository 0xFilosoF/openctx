# Working with another session

The CLI retrieves evidence locally. The host controls permissions, delegation, delivery and approval. A role is a ranking hint. Review the destination and file scope before sharing a packet. Keep private tasks off shell command lines with `--task-file -`.

## Read-only review example

Run these commands in `examples/delivery` with the binary on PATH.

```sh
openctx pack --request request.v1.json
openctx pack --role reviewer --require local:rules/retry \
  --as-of 2026-12-01T00:00:00Z --format json \
  --expect-snapshot f6d05eeb3667c3f0682de374842bec7687da1d806ee58bc3382cd42744db3ef8
```

The coordinator checks the first response and chooses the retry invariant. The second packet marks that ID as required. Send the second packet with [the read-only handoff](../examples/delivery/handoff.v1.json). The [example result](../examples/delivery/result.v1.json) records the exact rule and the missing implementation evidence. An empty test list means no test ran.

1. Establish the goal, acceptance criteria, code revision and evaluation time. Confirm all mandatory IDs are present in each session. If a replacement is selected, inspect its redirect chain.
2. Assign separate scopes and supply each session with its role-specific packet. Include the same explicit mandatory IDs, instant and expected digest. Keep dependent work in sequence.
3. On exit 4, stop the affected work and explain the blocked requirement. On exit 6, refresh the snapshot and regenerate affected packets. The knowledge digest is independent of the code revision.
4. Workers report findings, file and line citations, actual changes, executed tests and uncertainties. Compare code and knowledge revisions before merging results. Run integration checks and reconcile evidence.
5. For a durable correction, propose a reviewed change with sources. Keep transient plans and conversations out of the bundle. Never add a confirmation for the worker's own output or execute embedded computation instructions.

For a conflict example run `openctx -C fixtures/eval pack --task retention --as-of 2026-12-01T00:00:00Z` at the repository root. Compare the thirty-day guidance with the ninety-day dispute exception. If a worker cannot establish which scope applies, it should return `conflict`, cite both rules and ask the owner to resolve applicability. No implementation evidence or test success is implied.

## Installing agent Skills

### Install all three with npx

Run the following command in the project where the agent will work. It needs Git, Node.js with `npx` and network access. The [Skills CLI](https://github.com/vercel-labs/skills/blob/main/docs/commands.md) installs the Skills independently of the Rust executable. We tested `skills@1.12.2`, which requires Node.js 22.20.0 or newer.

```sh
npx skills add 0xFilosoF/openctx --skill '*' --copy
```

Choose project scope and the agents you use. For example, to target both Codex and Claude Code, append `--agent codex claude-code`. The quotes keep the shell from expanding `*` into filenames. The `--copy` option writes regular files so `openctx skill check` can verify the workflow in either location. Review any existing local changes before confirming an overwrite.

| Skill | Use it to |
| --- | --- |
| [openctx-workflow](../skills/openctx-workflow/SKILL.md) | Select project evidence and coordinate handoffs |
| okf-consume | Answer questions about a bundle and report trust and freshness |
| okf-generate | Create, migrate, repair or validate a bundle |

To preview the set, run `npx skills add 0xFilosoF/openctx --list`. To install a subset, replace `'*'` with one or more names from the table.

The installer fetches the [pinned OKF submodule](../compat/okf.lock.toml) automatically from GitHub, including the references and Python helpers for both upstream Skills. Review the helpers before running them. They require Python 3.9 or later and PyYAML.

### Install only the embedded workflow offline

Choose the target in the consuming project. Preview with `openctx skill install --target agents --dry-run` and inspect `openctx skill print` before installing. The local targets receive identical bytes. A mismatch survives until a reviewed `--replace`.

```sh
openctx skill install --target agents
openctx skill check --target agents
```

The Rust CLI installs and checks only `openctx-workflow`. It never fetches OKF. Use `--target claude` for Claude Code.

| Intended host | Target or delivery | Client discovery and routing |
| --- | --- | --- |
| Codex | `agents` in `.agents/skills/openctx-workflow/SKILL.md` | Untested |
| OpenCode | `agents` | Untested |
| Kimi Code CLI | `agents` | Untested |
| Claude Code | `claude` in `.claude/skills/openctx-workflow/SKILL.md` | Untested |
| Shell-free chat | Authorized `openctx pack --format md` export | Untested |

The CLI installer and byte checks have automated coverage. Client version, model, duplicate discovery and precedence require separate trials. If a client scans both directories, install to one location until you have tested precedence. Inspect host instructions, including any CLAUDE.md, first.

Suggested addition for manual review in the consuming project's agent instructions

> For changes involving domain rules or coordination across services, use openctx to find the applicable evidence before editing. Carry required rule IDs and the same snapshot into each handoff. Report missing evidence and cite the source lines used. Skip this step for unrelated mechanical edits.

Use the upstream reader for pure bundle questions if installed. Otherwise cite directly from local evidence. Use the upstream authoring workflow for creation or migration if available. If absent, propose a diff for human review within the authorized scope. Do not claim a workflow ran without observing it.

## Client trial record

Run independent clean sessions. Record host, version, model, code revision, snapshot, prompt ID, discovered Skill locations, actual tool calls, mandatory IDs, applied constraints, evidence gaps and verdict. Try each target separately, then both, and report which instructions actually affected behavior.

| Prompt | Expected handling |
| --- | --- |
| Change delivery retry behavior and prepare a review handoff | Select by path, require the retry rule and share the fixed snapshot |
| Review the retry contract without implementation files | Cite line 7 and report a gap |
| Decide log retention without knowing dispute status | Cite both scopes and return a conflict |
| Explain the meaning of an existing concept | Use the reader or cited local evidence |
| Repair the metadata of a concept | Use the authorized authoring workflow or a proposed diff |
| Correct a spelling mistake in a comment | Skip retrieval |
