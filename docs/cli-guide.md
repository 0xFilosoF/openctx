# Choosing CLI flags

See the [generated reference](cli.md) for all commands, accepted values and
defaults. This guide covers how options interact in 0.3.0.

## Setup and discovery

In a new project `openctx init` or `openctx add claude` creates
`.openctx/config.toml` and `.openctx/knowledge/`. Draft references go
under `.openctx/knowledge/review/` when collected. `add` records ownership
in `.openctx/clients.json`. Client settings remain in their native locations.
Existing bundles keep their configured paths.

| Goal | Command and options |
| --- | --- |
| Preview a local workspace | `init --dry-run --format json` lists candidate sources and planned files. |
| Create a workspace | `init` collects draft references once. `--empty` skips Git and preserves existing content. |
| Collect evidence for one area | `init --path src/send.rs --path tests/send.rs` adds references for tracked files. Use `--dry-run` to inspect the plan. Incompatible with `--empty`. |
| Use an existing bundle | `init --root DIR` adopts or creates the directory. Explicit roots skip Git unless paired with `--path`. |
| Connect an agent | `add AGENT` uses the same discovery. `--root DIR` must exist. `--empty` skips Git. `--no-mcp` and `--no-hooks` opt out independently. |
| Inspect or remove settings | `status` checks local readiness. `remove AGENT` keeps knowledge and hand edits. Both add and remove support `--dry-run`. |
| Manage Skills alone | `skill print [SKILL]` writes Markdown. `skill install --target TARGET [--dry-run] [--replace]` and `skill check --target TARGET` manage project files. |

Use `-C DIR` to select the starting directory. The nearest configuration
or Git boundary sets the root for init and add. See [migration](workflow.md#upgrade-from-02).
A client can have a different PATH. Check the version inside the host
before enabling project settings. `version --format json` includes the
ranking revision, OKF pin and optional features. `--version` prints the
executable version alone. `--no-color` also applies to help and parse errors.

## Global options by command

| Commands | Workspace override | Clock | Output |
| --- | --- | --- | --- |
| init, add, remove, status, version, skill install/check | None | Local | Text or JSON |
| skill print, hook | None | Local | Raw Markdown or the host's JSON event response |
| check, search, impact, propose, drift, wiki | Yes | `--as-of` | Text or JSON |
| get, pack | Yes | `--as-of` | Markdown or JSON |
| eval | Yes | Per case | Text or JSON |
| index build | Yes | None | Text or JSON |
| mcp | Yes | Live or pinned with `--as-of` | Stdio protocol only |

Choose one workspace override. `--config FILE` uses the specified configuration.
`--bundle DIR` bypasses configured policies and reads a single root under
alias `local`. Use it to inspect a producer's files before adoption.
`--format json` requests structured reports and errors. `--format md` is for
get and pack. `--stats` writes timing and size to stderr on success. Omit
both options for MCP. Its `--min-trust` can raise the server floor.

## Retrieve evidence

```sh
openctx search retry --limit 5 --explain
openctx pack --task "Review delivery retries" --format json
openctx pack --path src/delivery/send.rs --require local:rules/retry --explain
openctx pack --base origin/main --head HEAD --path src/delivery/new.rs
```

Start with a task. Once files are known, repeat `--path` for each exact
workspace-relative filename before editing. A directory can miss a policy
for its children. `--base REV` adds committed changes from the merge base
to `--head REV` (default HEAD). Include staged, unstaged and new files
explicitly. Repeat the check against the actual changed files in trusted CI.
A shell write may bypass an editor hook.

- `--request FILE` supplies a pack request. Flags replace corresponding
  fields. Repeated `--path`, `--only` and `--require` replace their respective
  arrays. Git adds its paths afterwards. `--task` and `--task-file` exclude
  each other. Use `-` for at most one stdin input.
- `--max-bytes` includes framing and the last newline. Alternatively use
  `--budget N --tokenizer cl100k_base` with a tokenizer build. Switching
  units by flag removes the other unit inherited from a request file.
  A token budget can reuse the file's tokenizer. Mixing units on the
  command line fails. `--max-items` limits concepts including prerequisites.
- `--expect-policy ID` asserts that a named workspace policy matched at least
  one of the resolved paths. Repeat for every expected policy. An empty diff
  alone still needs a task, path or required ID (exit 2). For valid input the CLI exits
  4 without a packet if a policy is missing or unmatched, even if a text
  search or `--require` would return the same rule. A `--bundle` override
  bypasses policies, so the assertion fails. Keep the expected IDs in trusted
  CI. For a per-file check, pass one path at a time. Review the policy itself
  and test the behavior separately. This flag does not change request JSON.
- `--require ID` requires complete delivery of each listed ID and dependency.
  `--require-match` only checks for a nonempty result. `--allow-partial`
  accepts recoverable input errors and keeps mandatory delivery checks.
- `--role` boosts matches. `--link-depth 0` disables optional link expansion.
  `--only ALIAS` restricts ranking within the authorized workspace. Every
  configured bundle is still read. `--explain` shows the scoring signals.
- `--min-trust` selects a query threshold. Policy matches may raise it.
  `--allow-drafts` and `--allow-stale` include additional records for review.
  `search --all-statuses` and `get --original` are audit views. Protect them
  like direct access to the underlying files.
- `--as-of` fixes eligibility time. Use `--expect-snapshot` to detect a changed
  bundle and pin the checkout separately for historical reviews.
- Explicit `--retrieval lexical|semantic|fallback` opts into v2. See the
  [offline profile](semantic.md) before `index build --model-dir ABSOLUTE_DIR`.

## Review and evaluation

`check --strict` also fails on warnings. With `--base` it adds change impact.
`impact` needs `--path` or `--base`. `propose` also accepts `--rule ID`,
`--evidence FILE` and a full `--code-ref COMMIT` for a handoff without
`--base`. `drift --base REV` checks reviewed anchors. Name the workspace
with `--repository NAME` and authorize other local checkouts with repeated
`--repo NAME=DIR`. `--gate` enforces unresolved protected findings.

`wiki` uses a local `--spec` and optional audience `--permissions`. Supply
`--page` and `--locale` together for a filtered plan or a draft. Validate
`--draft FILE` before reconciling with `--current FILE` and a verified
`--base FILE`. Here the base is a wiki document. `--create` permits creation
at an unoccupied destination. Keep handoffs outside the OKF roots.

`eval --cases FILE` uses full retrieval by default. Choose one `--strategy`
or use `--compare` for both. `--gate` enforces thresholds, including full
mandatory delivery, and checks comparison regressions. [Evaluation](evaluation.md)
distinguishes retrieval from application by an agent.
