# Working with another session

The CLI retrieves evidence locally. The host controls permissions, delegation, delivery and approval. A role is a ranking hint. Review the destination and file scope before sharing a packet. Keep private tasks off shell command lines with `--task-file -`.

## Read-only review example

Run these commands in `examples/delivery` with the binary on PATH.
The [configuration](../examples/delivery/.openctx/config.toml) selects
`.openctx/knowledge/`. The ID `local:rules/retry` points to
[.openctx/knowledge/rules/retry.md](../examples/delivery/.openctx/knowledge/rules/retry.md).

```sh
openctx pack --request request.v1.json
openctx pack --role reviewer --require local:rules/retry \
  --as-of 2026-12-01T00:00:00Z --format json \
  --expect-snapshot 0f11ea81893a0f5a70ed5624f8e410c93d38bb71eb0279601ba8ebb7d8616d8e
```

The coordinator checks the first response and chooses the retry invariant. The second packet marks that ID as required. Send the second packet with [the read-only handoff](../examples/delivery/handoff.v1.json). The [example result](../examples/delivery/result.v1.json) records the exact rule and the missing implementation evidence. An empty test list means no test ran.

1. Establish the goal, acceptance criteria, code revision and evaluation time. Confirm all mandatory IDs are present in each session. If a replacement is selected, inspect its redirect chain.
2. Assign separate scopes and supply each session with its role-specific packet. Include the same explicit mandatory IDs, instant and expected digest. Keep dependent work in sequence.
3. On exit 4, stop the affected work and explain the blocked requirement. On exit 6, refresh the snapshot and regenerate affected packets. The knowledge digest is independent of the code revision.
4. Workers report findings, file and line citations, actual changes, executed tests and uncertainties. Compare code and knowledge revisions before merging results. Run integration checks and reconcile evidence.
5. For a durable correction, propose a reviewed change with sources. Update rules after the code that they describe is merged into the main branch, in a separate pull request or a later CI step. Keep transient plans and conversations out of the bundle. Never add a confirmation for the worker's own output or execute embedded computation instructions.

For a conflict example run `openctx -C fixtures/eval pack --task retention --as-of 2026-12-01T00:00:00Z` at the repository root. Compare the thirty-day guidance with the ninety-day dispute exception. If a worker cannot establish which scope applies, it should return `conflict`, cite both rules and ask the owner to resolve applicability. No implementation evidence or test success is implied.

## Existing OKF

New bundles live in `.openctx/knowledge/` by default. If a producer already
maintains `.okf/knowledge/`, try it in place before installing integrations.
The last command records that directory in `.openctx/config.toml` on first setup.

```sh
openctx --bundle .okf/knowledge check --format json
openctx --bundle .okf/knowledge search retries
openctx --bundle .okf/knowledge pack --path src/send.rs --explain
openctx add claude --root .okf/knowledge
```

A successful text search and an empty path lookup are compatible. Look at
`path_mapped` in the check report. It counts concepts with a file hint,
including drafts. Dot entries below a root are skipped. A hidden directory
can itself be a selected root. Review diagnostics before enabling strict CI.
For `type: code_file`, a relative `source_path` is a literal hint when
`x-openctx-paths` is absent. See [ADR 0015](adr/0015-existing-okf.md).

To require an existing concept without modifying its source, use the actual
ID returned by search and append a policy to `.openctx/config.toml` or the existing `openctx.toml`.

```toml
[[policies]]
id = "delivery"
paths = ["src/delivery/**"]
require = ["local:rules/retry"]
```

Check the configuration with `openctx check --strict`. Then run
`openctx pack --path src/delivery/send.rs --explain --format json` and
verify the required flag, full text and ID. A CLI `--bundle` override
bypasses workspace policies. Omit it for this test.

## First knowledge bundle

```sh
openctx init --dry-run --format json
openctx init
openctx status --format json
openctx search Review --all-statuses
```

New projects use `.openctx/config.toml` and `.openctx/knowledge/`.
Look for collected drafts in `.openctx/knowledge/review/`. A reviewed rule
can live at `.openctx/knowledge/rules/retry.md`.
`init` and the first `add` share discovery and collection. An unambiguous
`knowledge/`, `.okf/knowledge/` or `.openctx/knowledge/` is adopted in place.
Resolve multiple candidates or a nonstandard OKF index with `--root DIR`.
`init --root DIR` can create the directory. `add --root DIR` needs an existing
directory. Explicit roots and previously configured projects skip automatic collection.
`init --empty` and `add claude --empty` skip Git and preserve existing files.

Collection pins local HEAD. The JSON report lists the revision, shallow
and truncation flags, counts and selected IDs. Inspect each candidate with
`openctx get ID --original` using its reported ID for authorized local audit only.
This view includes unapproved material outside normal delivery. For a test,
check the assertion and implementation. For a decision, follow its references
and look for later changes. Write one scoped rule with sources, have it reviewed
and mark it stable once approved. Remove obsolete draft references during review.
Ordinary requests exclude drafts. Without readable Git history the report can
show `no_repository` or `unavailable`. A limit error aborts the transaction.
See [ADR 0016](adr/0016-initial-evidence.md) for collection limits.

### Collect for one module

If the first twelve references omit an important area, name up to twelve
distinct, tracked files at the workspace root. These examples assume a
delivery module with its own test. Use the actual paths in your project.

```sh
openctx init --path src/delivery/send.rs --path tests/send.rs --dry-run
openctx init --path src/delivery/send.rs --path tests/send.rs --format json
openctx pack --allow-drafts --path src/delivery/send.rs --format json
```

`init --path` works on first setup and on an existing store. It adds
references under `review/`. Exact inputs come first, followed by tests and
documentation changed together with the named implementation files. Selection
is bounded. Both modes skip changes to more than eight implementation
files and cite the smallest shared change for each pair. A shared commit
gives a lead to investigate. Confirm actual
behavior in code and tests. Include the test path explicitly if history
cannot connect it. Missing files, directory names, globs and incompatible
options fail before writes.

A non-default store requires both `--root DIR` and `--path FILE` to add
drafts. Plain adoption never writes knowledge. Collection declines to add
unreviewed references when the host enables ordinary delivery of drafts.
For an existing store, inspect `collection.added` and `collection.preserved`.
OpenCtx leaves earlier versions and hand edits intact. Review preserved files
against HEAD before relying on them. Repeating the same request at the same
revision has no effect on files.

Use `next_action` to start the review with a specific ID. Check the source
and subsequent changes, distinguish observations from team decisions, and
identify an observable regression test. Write a separate Rule draft and run
`openctx check --strict`. After approval, run ordinary `pack --path FILE`,
confirm the rule is present in full, then test the implementation.
`eligible_rules` is the workspace lookup count. It cannot certify coverage
of a particular file. A null count means the workspace needs diagnosis.
See [ADR 0019](adr/0019-scoped-collection.md) for limits and rollback.

### Upgrade from 0.2

An upgrade can keep `openctx.toml` and the existing bundle. Preserve
`.openctx/clients.json` when upgrading an installation managed by `add`.
From the project directory with 0.3.0 on PATH, run

```sh
openctx version
openctx add claude --dry-run
openctx add claude
openctx skill check --target claude
openctx status --format json
```

Repeat the original options such as `--no-hooks` or `--no-mcp` if you
disabled those integrations. Review the preview before applying it.
`add` can update the exact Skills installed by 0.2.0 when the matching
ownership record is present. Edited, unrecognized or independently
installed files can cause exit 7. Review and back up those files before
considering [manual replacement](#installing-agent-skills).

To adopt the default layout in a separate reviewed change, move only the
configuration to `.openctx/config.toml` first. Paths in it stay relative
to the project directory. To move the bundle too, move `knowledge/` to
`.openctx/knowledge/` and set `root = ".openctx/knowledge"`. Update links,
CI commands, snapshot pins and caches. Run `openctx check --strict`.
Existing ADRs or other OKF sources can stay where they are. Automatic
discovery fails if both configurations exist at the same level. Use
`--config FILE` for a one-off read. Earlier binaries require the legacy
location. Keep any backup outside the discovery path.

## Project setup

```sh
openctx add claude
openctx status --format json
openctx remove claude --dry-run
```

Run in a trusted checkout with the installed binary on PATH. The nearest
`.openctx/config.toml` or legacy `openctx.toml` wins. Otherwise setup starts at the first Git boundary,
including a linked worktree, or the current directory outside Git.
Choose an existing relative directory with `--root` when a nonstandard OKF
index is detected. Setup leaves all Markdown in the bundle untouched. A
workspace with eligible knowledge gets a read-only lookup of a known ID. For an
empty workspace give the returned first task to `openctx-author`.

| Agent | Project location | Reader and author | Edit fallback |
| --- | --- | --- | --- |
| `claude` | [Project MCP](https://code.claude.com/docs/en/mcp) in `.mcp.json` | `.claude/skills` | [Hooks](https://code.claude.com/docs/en/hooks) in `.claude/settings.json` |
| `codex` | [Trusted project MCP](https://developers.openai.com/codex/mcp/) in `.codex/config.toml` | `.agents/skills` | [Hooks](https://developers.openai.com/codex/hooks/) in `.codex/hooks.json` |
| `opencode` | [Local MCP](https://opencode.ai/docs/mcp-servers/) in `opencode.json` or existing `opencode.jsonc` | `.agents/skills` | Skill and CLI |
| `pi` | [Project MCP](https://github.com/earendil-works/pi/blob/main/packages/coding-agent/docs/mcp.md) in `.pi/mcp.json` with direct exposure | `.agents/skills` | Skill and CLI |

Approve project settings in the client. A client can ignore untrusted
project files. Use `--no-mcp` for CLI-only access and `--no-hooks` to omit
hooks. An existing compatible unowned entry is never removed. Exit 7 means
setup found a conflicting entry. Review it before retrying. When upgrading
from manually installed Skills, check the installed bytes as described below.

`status` reports a verified local ID only after a successful read.
`executable_on_path` compares the first candidate in this process's PATH
with the running file by canonical path. It never starts that candidate.
A missing or different file is a reason to check `openctx version` inside
the actual client environment. Shell aliases, executable permissions and
client-specific search paths can change the outcome. A configured
server or hook still needs a client trial. The local Skill byte check can be
verified, missing or degraded. Disabled means an opt-out, unsupported means
this adapter does not install that capability. The receipt in
`.openctx/clients.json` contains ownership digests. Keep it with the managed
files. For uninstall run `openctx remove AGENT`, inspect `preserved` entries
and review the Git diff. Configuration and knowledge stay in place.
Setup refuses to write inside a global client directory selected by the
environment. Unix replacements retain the original file's access bits.

### When the agent starts

Before implementing, reviewing or delegating in a new scope, use
`openctx_pack` (the client may prefix the tool name) with the task and known
paths. If unavailable, invoke `openctx pack` through the reader Skill. Check
again when a path becomes known, scope changes, a deadline passes or a new
snapshot is observed. Reuse an unchanged packet. Fetch excerpts in full.
Stop the affected action when a mandatory group fails. A coordinator checks
the returned IDs and sends the same snapshot, evaluation time, required IDs
and separate code revision to each delegate. Use independent tests for compliance.

An empty MCP lookup can occur when the project only has draft references.
Check the paths, omissions, current code and tests. The [MCP guidance](adr/0018-mcp-guidance.md)
can direct authorized authors to review drafts with the local CLI. The
server provides no write or audit tools. After review check normal delivery
by path. For each required rule record its ID, an acceptance check and the
observed result, including any behavior that remains untested.

Supported edit events trigger a fallback check of the actual target paths.
A current post-tool receipt suppresses duplicate delivery. Without one the
hook evaluates a path-only pack locally. For Codex, or a required group in
Claude Code, the first edit pauses with evidence for review. Retry after
reading the cited rules. Optional Claude Code evidence uses additional context.
Missing or timed-out evidence leaves the edit blocked. Shell edits, clients
that ignore hooks and untrusted projects need separate enforcement. An
advisory Skill cannot enforce policy. See [the adapter decision](adr/0007-setup.md).

### External installer

An installer such as `jf` can invoke these commands in the selected checkout.
This Python example uses the standard library only and does not change client trust.

```python
import json
import subprocess

subprocess.run(["openctx", "add", "codex"], check=True)
status = json.loads(subprocess.check_output(["openctx", "status", "--format", "json"]))
if status["clients"]["codex"]["state"] != "configured":
    raise SystemExit("Review openctx settings")
print(status["next_action"])
```

## Installing agent Skills

| Skill | Use it to |
| --- | --- |
| [openctx-workflow](../skills/openctx-workflow/SKILL.md) | Select rules for a task, answer questions from them and coordinate handoffs |
| [openctx-author](../skills/openctx-author/SKILL.md) | Create, update, retire and validate rules |

Both Skills support a CLI-only route. They apply the same draft, freshness and replacement policy as the CLI.

### Install with openctx

Choose the target in the consuming project. Preview with `openctx skill install --target agents --dry-run` and inspect `openctx skill print` and `openctx skill print author` before installing. The local targets receive identical bytes. If either file differs from this build, nothing is written until a reviewed `--replace`.

```sh
openctx skill install --target agents
openctx skill check --target agents
```

### Install with npx

The [Skills CLI](https://github.com/vercel-labs/skills/blob/main/docs/commands.md) installs the same files independently of the Rust executable. It needs Git, Node.js and network access.

```sh
npx skills add 0xFilosoF/openctx --skill '*' --copy
```

Choose project scope and the agents you use. The quotes keep the shell from expanding `*` into filenames. The `--copy` option writes regular files so `openctx skill check` can verify them. Review any existing local changes before confirming an overwrite.

| Intended host | Target or delivery | Client discovery and routing |
| --- | --- | --- |
| Codex | `agents` in `.agents/skills` | See the trial record |
| OpenCode | `agents` | See the trial record |
| Kimi Code CLI | `agents` | Untested |
| Claude Code | `claude` in `.claude/skills` | See the trial record |
| Shell-free chat | Authorized `openctx pack --format md` export | Untested |

The CLI installer and byte checks have automated coverage. Client version, model, duplicate discovery and precedence require separate trials. If a client scans both directories, install to one location until you have tested precedence. Inspect host instructions, including any CLAUDE.md, first.

Suggested addition for manual review in the consuming project's agent instructions

> For changes involving domain rules or coordination across services, use openctx to find the applicable evidence before editing. Carry required rule IDs and the same snapshot into each handoff. Report missing evidence and cite the source lines used. Skip this step for unrelated mechanical edits.

Use `openctx-workflow` for questions about existing rules and `openctx-author` to change them. Without a Skill, cite directly from local evidence and propose a diff for human review within the authorized scope. Do not claim a workflow ran without observing it.

## Isolated client transport check

Use a trusted Linux x86-64 host with unprivileged user namespaces,
Bubblewrap, Python 3, Git, Bash and a disposable distribution containing
`bin/codex`, `bin/claude`, `bin/opencode` and `bin/pi`. Include their
runtime files, such as `codex-code-mode-host`, Node.js (tested with
24.21.0) and the pi packages. Keep relative links within the distribution.
It must contain only the executable tools and their dependencies.
Use the versions in the table for comparable results.

```sh
cargo build --locked --release
python3 scripts/client_trial.py --tools "$CLIENT_TOOLS" --binary target/release/openctx
```

Append `--client claude` to select one installation. The [launcher](../scripts/client_trial.py)
mounts the distribution and system tools read-only, clears the environment
and isolates the network, Git checkouts and home directory. Each client
uses its own scratch space and synthetic credentials. Only the test
projects receive the required client approvals. Loopback responses
request actual MCP calls and file operations. A local wrapper counts packs
and hook deliveries, and removes server guidance for the second condition.
The third condition reinstalls with `--no-mcp --no-hooks`. It reads the
installed workflow Skill and calls the local CLI with a synthetic task file.
The resulting JSON reports tool discovery, two edits per condition, when the
rule became visible and the removal check. No real API key or user profile
is needed.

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

### Linux client transport smoke run

Synthetic delivery repository, 2026-12-27. Each row covers a fresh local
clone and a linked worktree, two sessions per condition. A loopback model
stub requested a path pack, checked that the retry text reached the next
model request before a file existed, then requested two edits to that file.
The real clients ran offline in disposable profiles. This measures tool
delivery when requested. A stub cannot measure whether a model independently
chooses the right tool or applies a rule correctly.

| Client | Discovery in both checkouts | First tool | Evidence before first edit | Additional packs on second edit | Forced edit without server instructions | Clean removal |
| --- | --- | --- | ---: | ---: | --- | ---: |
| Codex CLI 0.180.0 | Two Skills and four MCP tools | `mcp__openctx.openctx_pack` | 2/2 | 0/2 | Hooks unapproved, no automatic delivery | 2/2 |
| Claude Code 2.1.358 | Project MCP pending until enabled in the test profile | `mcp__openctx__openctx_pack` | 2/2 | 0/2 | Pre-edit context once, visible on next model request | 2/2 |
| OpenCode 1.19.6 | Project MCP and Skills | `openctx_openctx_pack` | 2/2 | 0/2 | No automatic delivery | 2/2 |
| pi 1.12.0 | Project Skills and direct MCP tools with project approval | `mcp__openctx__openctx_pack` | 2/2 | 0/2 | No automatic delivery | 2/2 |

The second condition removed the server instructions and forced a write
without a preceding lookup. Claude Code ran its pre-edit command and reused
the receipt on repeat writes. Codex listed both hooks as untrusted even
after project trust. Review them separately in the host. The Rust suite
exercises the hook payload directly, including denied rules. The two other
adapters rely on the Skill and CLI when guidance is missing. Do not treat
advisory fallback as a gate.

In the third condition the stub requested a Skill read, a shell command
and two edits. Codex used `exec_command`, Claude Code used `Read` and
`Bash`, and OpenCode and pi used `read` and `bash`. All four clients saw
the workflow instructions and received the rule via one CLI call per
checkout before the first edit. No MCP tools were exposed. Removal after
each setup left the original workspace, knowledge and synthetic edited file.
No model API, private task, client credential or host profile was used.

## After the implementation lands

Use [the proposal workflow](review.md) to review cited decisions and prepare a separate knowledge change. The CLI leaves approval and publication to the maintainer.
