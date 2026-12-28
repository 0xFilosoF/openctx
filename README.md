# openctx

**Give a coding agent the project decisions that apply to the files it is
changing.** Keep definitions in your glossary and the reasoning in your
architecture decision records (ADRs). OpenCtx lets you make a decision
and its prerequisites mandatory for a path, then check their delivery
before the agent edits code.

Suppose Claude Code is changing a delivery worker. The glossary explains
what an event is. One ADR says to reuse its ID on retries. Another says to
persist that ID before the first send. A worker can pass a retry test and
still duplicate an event after a restart if the second decision is missed.

| Change | What to require | What to test in the implementation |
| --- | --- | --- |
| Retry a delivery | Event identity and persistence order | Restart after a timeout and check the same ID is used. |
| Export test durations for CI | File output and filtering rules | Disable the terminal and check the exact rows in the file. |
| Delete closed tickets | Retention windows and legal holds | An expired ticket on hold must survive cleanup. |

OpenCtx reads local OKF 0.3 Markdown. A matched policy returns all required
texts with citations or fails without a packet if a prerequisite is missing,
expired or below the review threshold. The host must check the intended
policy matched. Tests still decide whether the code works.

If your agents reliably find and apply linked ADRs, keep that workflow.
In [24 small coding runs](https://github.com/0xFilosoF/openctx/blob/main/docs/decision-checks.md),
linked docs and OpenCtx each passed 8/8 behavior checks, compared with
4/8 for short instructions alone. In a [pytest CSV experiment](https://github.com/0xFilosoF/openctx/blob/main/docs/business-use.md)
both documented approaches yielded two accepted patches out of three.

## Where files go

In a new project, `openctx init` and the first `openctx add claude` use
`.openctx/` at the project root. Both examples below use this layout.

```text
.openctx/
  config.toml      # bundle roots and path policies
  knowledge/       # OKF Markdown, including your glossary and ADRs
    review/        # draft references when setup finds Git evidence
  clients.json     # ownership records for integrations managed by add
```

`openctx init --empty` creates the workspace without collecting drafts.
Claude Code still reads its own `CLAUDE.md`, `.claude/skills/`,
`.claude/settings.json` and `.mcp.json`. Existing OKF files can stay in
`docs/adr/` or another configured directory. See
[using existing decisions](https://github.com/0xFilosoF/openctx/blob/main/docs/business-use.md#keep-existing-decisions-in-place)
and [upgrading from 0.2](https://github.com/0xFilosoF/openctx/blob/main/docs/workflow.md#upgrade-from-02).

## Require a glossary and two ADRs

In `examples/glossary/`, [.openctx/knowledge/GLOSSARY.md](examples/glossary/.openctx/knowledge/GLOSSARY.md)
defines an event and an attempt. The [policy](examples/glossary/.openctx/config.toml)
for `src/outbound/**` requires the [retry ADR](examples/glossary/.openctx/knowledge/adr/retry.md).
Its OKF header makes the glossary and the
[persistence ADR](examples/glossary/.openctx/knowledge/adr/identity.md)
mandatory with `x-openctx-requires: ["/GLOSSARY.md", "/adr/identity.md"]`.
The leading `/` starts at the bundle root (`.openctx/knowledge/` here).
Policy paths start at the project root.

From this checkout, try

```sh
cargo run --locked -- -C examples/glossary pack --path src/outbound/send.py \
  --expect-policy outbound --format json --explain
```

You should see `local:adr/retry`, `local:GLOSSARY` and `local:adr/identity`
in full. Delete the glossary in a disposable copy or change the destination
to `src/moved.py`. The host now gets exit 4 with no packet. It can stop the
edit and ask the team to restore the missing decision or fix the scope.

**Limits.** A Markdown link alone makes no delivery guarantee. OpenCtx
requires whole documents, so split a large glossary into individual terms
when scope matters. `init` collects draft references and an owner approves
the rules. `check --strict` checks structure and dependencies. Contradictory
prose can still pass. Use review and behavior tests to catch it.

## Install

Use Rust 1.94 or newer. Check for an existing executable with `command -v openctx` on Unix or `Get-Command openctx` in PowerShell. Other projects use this name. Check the package owner and use a separate Cargo `--root` to keep installations side by side.

To install 0.3.0 from this checkout, run

```sh
cargo install --path . --locked
openctx version --format json
```

Once published, use `cargo install openctx --version '=0.3.0' --locked`
for the same release from crates.io. Check the version in the client environment.
Append `--features tokenizer` to either install command for offline `cl100k_base` token budgets. For optional offline multilingual discovery, use `--features semantic` and [provision the pinned local profile](https://github.com/0xFilosoF/openctx/blob/main/docs/semantic.md). Installation writes the Cargo executable only.

### Connect Claude Code

From a trusted project checkout, preview the changes, then connect Claude Code.

```sh
openctx add claude --dry-run
openctx add claude
openctx status --format json
```

For other clients use `codex`, `opencode` or `pi`. Review project settings
and approve them in the client. Preview with `--dry-run`, use `--no-mcp` for
CLI delivery or `--no-hooks` to skip edit hooks. On first setup, use
`--root "existing directory"` to select an existing bundle. Otherwise
openctx keeps the nearest workspace, adopts an unambiguous existing
bundle or creates `.openctx/config.toml` and `.openctx/knowledge/`.
On first setup it can collect review drafts from local Git. Use
`openctx add claude --empty` to skip collection. Global settings stay intact.

Review `.mcp.json`, `.claude/settings.json` and `.claude/skills/`. In a new
Claude Code session try this request, replacing the path with a real file.

> Before editing `src/delivery/send.rs`, call `openctx_pack` with the task
> and exact path. List each required decision and a test that could catch
> a violation. If a required decision is unavailable, stop and tell me why.

A fresh collection contains draft references. Review them before expecting
rules in a normal packet. Preview removal with `openctx remove claude --dry-run`.

[Setup and removal](https://github.com/0xFilosoF/openctx/blob/main/docs/workflow.md#project-setup)
preserve hand edits, shared Skills and every knowledge file.

Thanks to [Hugging Face Funes](https://github.com/huggingface/funes) for the one-command onboarding idea and to the authors of [PR #318](https://github.com/huggingface/funes/pull/318) for showing how first-action guidance can help agents consult project rules.

### Install the agent Skills manually

Two Skills teach an agent to use the CLI. `openctx-workflow` finds and applies rules. `openctx-author` writes, retires and validates them. Both work through the `openctx` executable and need no Python.

```sh
openctx skill install --target claude
```

Use `--target agents` for shared project Skills. To install with Node.js instead, run `npx skills add 0xFilosoF/openctx --skill '*' --copy` in your project. See [agent selection](https://github.com/0xFilosoF/openctx/blob/main/docs/workflow.md#installing-agent-skills).

## First local run

From the repository root, try the included synthetic workspace without installing the CLI.

```sh
cargo run --locked -- -C examples/delivery pack --path src/delivery/send.rs \
  --role backend --as-of 2026-12-01T00:00:00Z --explain
```

The regular build needs neither a submodule checkout nor Python. Cargo may need the network to download dependencies. The example returns a Markdown packet. Its citation and evidence include

```text
Retry (Rule) · local:rules/retry
.openctx/knowledge/rules/retry.md · lines 7–7
```

> Reuse the original event ID on every attempt.

The path matches `src/delivery/**`. The backend role adds a ranking bonus. Add the task `retry` to reproduce the [complete JSON packet](examples/delivery/packet.v1.json) with score 4,453,077. Both pack commands below return the same bytes.

```sh
./target/debug/openctx version --format json
./target/debug/openctx -C examples/delivery check --strict
./target/debug/openctx -C examples/delivery pack --task retry \
  --path src/delivery/send.rs --role backend --as-of 2026-12-01T00:00:00Z \
  --format json --explain
./target/debug/openctx -C examples/delivery pack --request request.v1.json
```

To repeat the pilot, run the held-out comparison. The full strategy must satisfy the quality gate. The report also includes the lexical baseline and per-case failures.

```sh
./target/debug/openctx -C fixtures/eval eval --cases held-out.jsonl \
  --compare --gate --format json
```

## Use your own project

Run `openctx init --dry-run` to preview file changes, then `openctx init`.
In a new project, `.openctx/knowledge/review/` can receive up to twelve draft
references to committed tests, glossaries and decisions. Review the sources
with `openctx search TERM --all-statuses`.
Use `openctx init --empty` to skip Git. Existing directories keep their contents.
For [existing OKF](https://github.com/0xFilosoF/openctx/blob/main/docs/workflow.md#existing-okf),
try `--bundle DIR` for a one-off read or `openctx init --root DIR` to keep using it in place.

For a large project, choose a tracked file. This also works after the first
setup. Substitute a real path from your repository.

```sh
openctx init --path src/delivery/send.rs --dry-run
openctx init --path src/delivery/send.rs --format json
```

Follow `next_action` to check the sources and propose one rule and a regression
test. `drafts` counts material awaiting review. When `eligible_rules` is zero,
ordinary requests can still be empty. See [scoped collection](https://github.com/0xFilosoF/openctx/blob/main/docs/workflow.md#collect-for-one-module).

Save a reviewed file such as [the retry rule](examples/delivery/.openctx/knowledge/rules/retry.md)
at `.openctx/knowledge/rules/retry.md` in a new project, then run

```sh
openctx check --strict
openctx search retry --explain
openctx get local:rules/retry
openctx pack --path src/delivery/send.rs --max-bytes 8192
openctx impact --path src/delivery/send.rs
```

For private task text, pass `--task-file -` and supply UTF-8 on stdin. The task is omitted from output. For machine use pass `--format json`. Outside MCP, successful commands write one LF-terminated result on stdout. Errors go to stderr with empty stdout. Size and timing from `--stats` go to stderr on success.

Discovery stops at the nearest `.openctx/config.toml` or legacy `openctx.toml`, up to and including the first Git boundary. Both layouts anchor paths at the project directory. Keep only one configuration per project. Use `--config FILE` for another workspace or `-C DIR` to change the starting directory. The [example configuration](examples/delivery/.openctx/config.toml) shows every default. Repeat `[[bundles]]` for separate local roots with unique aliases. A missing root fails the command.

See the [flag guide](https://github.com/0xFilosoF/openctx/blob/main/docs/cli-guide.md) for request overrides, working edits and command-specific exceptions.

## Selection and evidence

- IDs combine the alias and the relative Markdown path without the final extension, such as `local:rules/retry`. A nonempty string `type` is enough to define a concept.
- `x-openctx-paths` adds case-sensitive workspace globs. Rules for the changed paths come before text matches. `*` stays within one component and `**` can cross directories. `x-openctx-roles` boosts relevant records. `x-openctx-owner` supplies the review contact in impact reports.
- `x-openctx-requires` lists same-bundle paths such as `["/rules/identity.md"]`. Each `--require ID` and its dependencies must appear in full. An impossible requirement fails the request.
- Optional [workspace policies](https://github.com/0xFilosoF/openctx/blob/main/docs/adr/0005-path-policies.md) turn changed paths into mandatory IDs and a packet-wide trust floor. Use `pack --explain` to inspect matching paths and origins. Enforce protected checks from a trusted checkout.
- Defaults are 16,384 UTF-8 bytes and eight concepts. For a tokenizer build, use `--budget 2048 --tokenizer cl100k_base`. Limits cover the final serialization, including the last newline. Optional excerpts use complete sections or blocks for lexical hits and the best supporting passage for vector hits.
- A packet reports `ok`, `partial` or `empty`. `partial` means that a rule was omitted or cut. Review warnings, omission counts and items with `excerpt`, and read a cut rule in full with `openctx get`. `--require-match` makes an empty lookup fail. `--allow-partial` permits recoverable format failures only. `--original` on get and `--all-statuses` on search are audit views.
- For a reproducible handoff, fix `--as-of`, pass `--expect-snapshot` and repeat shared `--require` IDs. A role is a relevance hint. `--only` limits ranking within a snapshot that still reads every configured root. Configure separate workspaces for different access rights.
- For committed changes use `--base REV`. `--head REV` defaults to HEAD. The changes since their merge base are compared with local knowledge. A shallow clone may lack that commit, so fetch the full history in CI. Record the code revision separately for non-Git requests.

## Optional multilingual search

With the [local profile](https://github.com/0xFilosoF/openctx/blob/main/docs/semantic.md) provisioned, run `openctx index build --model-dir /absolute/path/to/local-model` and select `--retrieval semantic` for `search` or `pack`. Use `--retrieval fallback` to consult the model only when text has no eligible direct matches. A missing provider reports the reason and keeps the lexical result in fallback mode. An explicit mode opts into [v2 contracts](schemas/v2/). Omit the option for the original lexical behavior and v1 output.

## Local tools

Run `openctx mcp` as a [read-only stdio server](https://github.com/0xFilosoF/openctx/blob/main/docs/adr/0006-local-mcp.md) from the authorized project directory. It serves `openctx_pack`, `openctx_search`, `openctx_get` and `openctx_impact`. Set `--as-of` on startup for a pinned handoff. Other commands run independently of the server.

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Success, including allowed empty or partial output |
| 1 | Internal error |
| 2 | Usage, configuration, request or feature error |
| 3 | Read, containment or Git failure |
| 4 | Missing evidence, blocked requirement or insufficient budget |
| 5 | Failed check, resource ceiling or failed evaluation |
| 6 | Snapshot changed or did not match |
| 7 | Write conflict or Skill drift |

## Boundaries

Ordinary commands run locally without a service, API key, Python, Git, model or installed Skill. No analytics, fetching or document execution takes place. Trust describes supplied metadata. No computation is attested. Review source material and authorize the destination before sharing evidence. Text may contain confidential data or adversarial instructions. Consistent reads under concurrent edits are best effort. Use an immutable checkout for strict reproduction.

The 0.2 interface supports one optional graph hop, at most eight redirect hops, 32 concepts per dependency closure, and at most 64 items per packet. The Rust library is an internal integration surface. The documented CLI and v1 wire semantics are compatible with 0.1 inputs.

## More information

- [Rust API documentation](https://docs.rs/openctx/) or run `cargo doc --locked --no-deps --open` from a checkout
- [Command reference](https://github.com/0xFilosoF/openctx/blob/main/docs/cli.md) and [technical specification](https://github.com/0xFilosoF/openctx/blob/main/docs/technical-specification.md)
- [Agent handoffs and client status](https://github.com/0xFilosoF/openctx/blob/main/docs/workflow.md) and the [workflow](skills/openctx-workflow/SKILL.md) and [author](skills/openctx-author/SKILL.md) Skills
- [Publishing rules to Wiki.js](https://github.com/0xFilosoF/openctx/blob/main/docs/wikijs.md)
- [Evaluation and benchmark method](https://github.com/0xFilosoF/openctx/blob/main/docs/evaluation.md) and [JSON Schemas](schemas/v1/)
- [Pinned OKF 0.3 specification](https://github.com/open-knowledge-format/open-knowledge-format/blob/dfef2d1572aba0f9a1b7d305f6cf02836b62cce1/SPEC.md) and [compatibility manifest](compat/okf.lock.toml)
- [Contributing](https://github.com/0xFilosoF/openctx/blob/main/CONTRIBUTING.md) and [security reporting](https://github.com/0xFilosoF/openctx/blob/main/SECURITY.md)

Licensed under [Apache-2.0](LICENSE).
