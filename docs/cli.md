# Command reference

Generated from the Rust argument definitions.

## `openctx`

```text
Task-scoped context selection for OKF bundles in Rust

Usage: openctx [OPTIONS] <COMMAND>

Commands:
  add      Connect a project agent and check the first eligible rule
  remove   Remove unchanged owned entries and keep all project knowledge
  hook     Read one supported PreToolUse or PostToolUse event from stdin
  status   Inspect project configuration, managed entries and local lookup health
  init     Adopt an existing OKF bundle or prepare review drafts from local Git
  mcp      Serve read-only tools over local MCP stdio. Use --as-of to pin a handoff
  version  Show binary, ranking, OKF pin and wire versions
  check    Report conformance, quality and policy findings
  index    Manage the optional local passage index
  search   Discover direct matches without graph expansion
  get      Read one qualified ID, following replacements by default
  pack     Select task evidence and fit the entire response to a budget
  impact   Map changed files to affected rules and their inbound links
  propose  Prepare a read-only review handoff for changed code and cited decisions
  drift    Compare committed changes and each rule's last reviewed code revision
  wiki     Prepare editable documentation without contacting the wiki
  eval     Measure retrieval and delivery on fixed JSONL cases
  skill    Manage the optional project-scoped agent Skills

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --config <FILE>
          Use this workspace file instead of discovery. Excludes --bundle

      --bundle <DIR>
          Read one OKF root with defaults, bypassing workspace policies

      --format <FORMAT>
          Use json for reports or md for pack and get. Omit for mcp and skill print

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze knowledge queries at an RFC 3339 instant. Eval uses case clocks

      --stats
          Print timing and size to stderr on success. Unavailable for mcp

      --no-color
          Disable color in help and argument errors

  -h, --help
          Print help

  -V, --version
          Print version
```

## `openctx add`

```text
Connect a project agent and check the first eligible rule.

New projects use .openctx/config.toml and .openctx/knowledge/. The client keeps its own settings. OpenCtx records managed entries in .openctx/clients.json.

Usage: openctx add [OPTIONS] <AGENT>

Arguments:
  <AGENT>
          [possible values: codex, claude, opencode, pi]

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --root <DIR>
          Adopt an existing project directory in place and skip Git collection

      --config <FILE>
          Use this workspace file instead of discovery. Excludes --bundle

      --empty
          Skip Git evidence on first setup. Existing files are preserved

      --bundle <DIR>
          Read one OKF root with defaults, bypassing workspace policies

      --no-mcp
          Install the CLI route without MCP

      --format <FORMAT>
          Use json for reports or md for pack and get. Omit for mcp and skill print

          [possible values: md, json]

      --no-hooks
          Skip project hooks

      --as-of <INSTANT>
          Freeze knowledge queries at an RFC 3339 instant. Eval uses case clocks

      --dry-run
          Preview all changes without writing files

      --stats
          Print timing and size to stderr on success. Unavailable for mcp

      --no-color
          Disable color in help and argument errors

  -h, --help
          Print help (see a summary with '-h')
```

## `openctx remove`

```text
Remove unchanged owned entries and keep all project knowledge

Usage: openctx remove [OPTIONS] <AGENT>

Arguments:
  <AGENT>
          [possible values: codex, claude, opencode, pi]

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --dry-run
          Show which owned settings would change without writing

      --config <FILE>
          Use this workspace file instead of discovery. Excludes --bundle

      --bundle <DIR>
          Read one OKF root with defaults, bypassing workspace policies

      --format <FORMAT>
          Use json for reports or md for pack and get. Omit for mcp and skill print

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze knowledge queries at an RFC 3339 instant. Eval uses case clocks

      --stats
          Print timing and size to stderr on success. Unavailable for mcp

      --no-color
          Disable color in help and argument errors

  -h, --help
          Print help
```

## `openctx hook`

```text
Read one supported PreToolUse or PostToolUse event from stdin

Usage: openctx hook [OPTIONS] <AGENT>

Arguments:
  <AGENT>
          [possible values: codex, claude, opencode, pi]

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --config <FILE>
          Use this workspace file instead of discovery. Excludes --bundle

      --bundle <DIR>
          Read one OKF root with defaults, bypassing workspace policies

      --format <FORMAT>
          Use json for reports or md for pack and get. Omit for mcp and skill print

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze knowledge queries at an RFC 3339 instant. Eval uses case clocks

      --stats
          Print timing and size to stderr on success. Unavailable for mcp

      --no-color
          Disable color in help and argument errors

  -h, --help
          Print help
```

## `openctx status`

```text
Inspect project configuration, managed entries and local lookup health

Usage: openctx status [OPTIONS]

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --config <FILE>
          Use this workspace file instead of discovery. Excludes --bundle

      --bundle <DIR>
          Read one OKF root with defaults, bypassing workspace policies

      --format <FORMAT>
          Use json for reports or md for pack and get. Omit for mcp and skill print

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze knowledge queries at an RFC 3339 instant. Eval uses case clocks

      --stats
          Print timing and size to stderr on success. Unavailable for mcp

      --no-color
          Disable color in help and argument errors

  -h, --help
          Print help
```

## `openctx init`

```text
Adopt an existing OKF bundle or prepare review drafts from local Git.

New projects use .openctx/config.toml and .openctx/knowledge/. Existing bundles stay in place. Use --empty to skip Git collection.

Usage: openctx init [OPTIONS]

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --root <DIR>
          Select or create an OKF directory. Collect there only with --path

      --config <FILE>
          Use this workspace file instead of discovery. Excludes --bundle

      --path <FILE>
          Add review references for these tracked files and related tests or docs. Repeatable

      --bundle <DIR>
          Read one OKF root with defaults, bypassing workspace policies

      --empty
          Skip Git evidence. Never clear an existing directory

      --dry-run
          Preview the selected root, evidence and file changes without writing

      --format <FORMAT>
          Use json for reports or md for pack and get. Omit for mcp and skill print

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze knowledge queries at an RFC 3339 instant. Eval uses case clocks

      --stats
          Print timing and size to stderr on success. Unavailable for mcp

      --no-color
          Disable color in help and argument errors

  -h, --help
          Print help (see a summary with '-h')
```

## `openctx mcp`

```text
Serve read-only tools over local MCP stdio. Use --as-of to pin a handoff

Usage: openctx mcp [OPTIONS]

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --min-trust <MIN_TRUST>
          Raise the minimum trust level for all tool calls

          [possible values: unverified, machine-confirmed, human-reviewed]

      --config <FILE>
          Use this workspace file instead of discovery. Excludes --bundle

      --bundle <DIR>
          Read one OKF root with defaults, bypassing workspace policies

      --format <FORMAT>
          Use json for reports or md for pack and get. Omit for mcp and skill print

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze knowledge queries at an RFC 3339 instant. Eval uses case clocks

      --stats
          Print timing and size to stderr on success. Unavailable for mcp

      --no-color
          Disable color in help and argument errors

  -h, --help
          Print help
```

## `openctx version`

```text
Show binary, ranking, OKF pin and wire versions

Usage: openctx version [OPTIONS]

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --config <FILE>
          Use this workspace file instead of discovery. Excludes --bundle

      --bundle <DIR>
          Read one OKF root with defaults, bypassing workspace policies

      --format <FORMAT>
          Use json for reports or md for pack and get. Omit for mcp and skill print

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze knowledge queries at an RFC 3339 instant. Eval uses case clocks

      --stats
          Print timing and size to stderr on success. Unavailable for mcp

      --no-color
          Disable color in help and argument errors

  -h, --help
          Print help
```

## `openctx check`

```text
Report conformance, quality and policy findings

Usage: openctx check [OPTIONS]

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --strict
          Fail on warnings as well as errors

      --base <REV>
          Add committed changes from the merge base with this revision. Excludes working edits

      --config <FILE>
          Use this workspace file instead of discovery. Excludes --bundle

      --bundle <DIR>
          Read one OKF root with defaults, bypassing workspace policies

      --head <REV>
          End revision, defaulting to HEAD

      --format <FORMAT>
          Use json for reports or md for pack and get. Omit for mcp and skill print

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze knowledge queries at an RFC 3339 instant. Eval uses case clocks

      --stats
          Print timing and size to stderr on success. Unavailable for mcp

      --no-color
          Disable color in help and argument errors

  -h, --help
          Print help
```

## `openctx index`

```text
Manage the optional local passage index

Usage: openctx index [OPTIONS] <COMMAND>

Commands:
  build  Build a private cache from the current authorized bundles. Requires the semantic feature

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --config <FILE>
          Use this workspace file instead of discovery. Excludes --bundle

      --bundle <DIR>
          Read one OKF root with defaults, bypassing workspace policies

      --format <FORMAT>
          Use json for reports or md for pack and get. Omit for mcp and skill print

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze knowledge queries at an RFC 3339 instant. Eval uses case clocks

      --stats
          Print timing and size to stderr on success. Unavailable for mcp

      --no-color
          Disable color in help and argument errors

  -h, --help
          Print help
```

## `openctx index build`

```text
Build a private cache from the current authorized bundles. Requires the semantic feature

Usage: openctx index build [OPTIONS] --model-dir <DIR>

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --model-dir <DIR>
          Absolute directory containing the pinned local E5 assets

      --config <FILE>
          Use this workspace file instead of discovery. Excludes --bundle

      --bundle <DIR>
          Read one OKF root with defaults, bypassing workspace policies

      --format <FORMAT>
          Use json for reports or md for pack and get. Omit for mcp and skill print

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze knowledge queries at an RFC 3339 instant. Eval uses case clocks

      --stats
          Print timing and size to stderr on success. Unavailable for mcp

      --no-color
          Disable color in help and argument errors

  -h, --help
          Print help
```

## `openctx search`

```text
Discover direct matches without graph expansion

Usage: openctx search [OPTIONS] <QUERY>

Arguments:
  <QUERY>


Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --limit <LIMIT>
          Return at most this many direct matches. Must be positive

          [default: 10]

      --all-statuses
          Include retired and filtered records in this audit view

      --config <FILE>
          Use this workspace file instead of discovery. Excludes --bundle

      --bundle <DIR>
          Read one OKF root with defaults, bypassing workspace policies

      --retrieval <RETRIEVAL>
          Select a retrieval mode and use v2 output. The default keeps lexical v1 output

          [possible values: lexical, semantic, fallback]

      --format <FORMAT>
          Use json for reports or md for pack and get. Omit for mcp and skill print

          [possible values: md, json]

      --only <ALIAS>
          Restrict selection to this bundle alias. Repeatable

      --as-of <INSTANT>
          Freeze knowledge queries at an RFC 3339 instant. Eval uses case clocks

      --min-trust <MIN_TRUST>
          Set the query trust floor. Mandatory path policies can raise it

          [possible values: unverified, machine-confirmed, human-reviewed]

      --allow-drafts
          Include draft concepts for review

      --stats
          Print timing and size to stderr on success. Unavailable for mcp

      --allow-stale
          Include concepts past their freshness deadline

      --no-color
          Disable color in help and argument errors

      --path <FILE>
          Exact workspace-relative file, such as src/send.rs. Repeat for more files

      --role <ROLE>
          Boost relevant concepts for this role

      --explain
          Include scoring signals and matched patterns

      --require-match
          Fail when no concepts match

  -h, --help
          Print help
```

## `openctx get`

```text
Read one qualified ID, following replacements by default

Usage: openctx get [OPTIONS] <ID>

Arguments:
  <ID>


Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --original
          Read the original record for audit

      --config <FILE>
          Use this workspace file instead of discovery. Excludes --bundle

      --only <ALIAS>
          Restrict selection to this bundle alias. Repeatable

      --bundle <DIR>
          Read one OKF root with defaults, bypassing workspace policies

      --min-trust <MIN_TRUST>
          Set the query trust floor. Mandatory path policies can raise it

          [possible values: unverified, machine-confirmed, human-reviewed]

      --allow-drafts
          Include draft concepts for review

      --format <FORMAT>
          Use json for reports or md for pack and get. Omit for mcp and skill print

          [possible values: md, json]

      --allow-stale
          Include concepts past their freshness deadline

      --as-of <INSTANT>
          Freeze knowledge queries at an RFC 3339 instant. Eval uses case clocks

      --stats
          Print timing and size to stderr on success. Unavailable for mcp

      --no-color
          Disable color in help and argument errors

  -h, --help
          Print help
```

## `openctx pack`

```text
Select task evidence and fit the entire response to a budget

Usage: openctx pack [OPTIONS]

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --request <FILE>
          Supply a request.v1 or request.v2 object. Use - for stdin

      --config <FILE>
          Use this workspace file instead of discovery. Excludes --bundle

      --task <TEXT>
          Task text for ranking. Use --task-file - for private text

      --bundle <DIR>
          Read one OKF root with defaults, bypassing workspace policies

      --task-file <FILE>
          Read up to 64 KiB of UTF-8 task text. Use - for stdin

      --format <FORMAT>
          Use json for reports or md for pack and get. Omit for mcp and skill print

          [possible values: md, json]

      --require <ID>
          Require a qualified ID and all of its prerequisites. Repeatable

      --as-of <INSTANT>
          Freeze knowledge queries at an RFC 3339 instant. Eval uses case clocks

      --expect-policy <ID>
          Fail unless each named workspace policy matched at least one path. Repeatable

      --expect-snapshot <SHA256>
          Require this snapshot digest, given as 64 lowercase hex digits

      --stats
          Print timing and size to stderr on success. Unavailable for mcp

      --max-bytes <MAX_BYTES>
          Serialized byte limit including the final LF (512..1048576). Excludes token limits

      --no-color
          Disable color in help and argument errors

      --budget <BUDGET>
          Token limit (128..262144). Supply --tokenizer cl100k_base and build with tokenizer

      --tokenizer <PROFILE>
          Token counting profile for --budget. Only cl100k_base is supported

      --max-items <MAX_ITEMS>
          Maximum concepts in the packet (1..64), including prerequisites

      --link-depth <LINK_DEPTH>
          Use links from matching concepts, 0 or 1. A linked concept that matches nothing else is added only when it declares the requested role

      --allow-partial
          Skip recoverable conformance errors and mark the packet partial

      --retrieval <RETRIEVAL>
          Select a retrieval mode and use v2 output. The default keeps lexical v1 output

          [possible values: lexical, semantic, fallback]

      --only <ALIAS>
          Restrict selection to this bundle alias. Repeatable

      --min-trust <MIN_TRUST>
          Set the query trust floor. Mandatory path policies can raise it

          [possible values: unverified, machine-confirmed, human-reviewed]

      --allow-drafts
          Include draft concepts for review

      --allow-stale
          Include concepts past their freshness deadline

      --path <FILE>
          Exact workspace-relative file, such as src/send.rs. Repeat for more files

      --role <ROLE>
          Boost relevant concepts for this role

      --explain
          Include scoring signals and matched patterns

      --require-match
          Fail when no concepts match

      --base <REV>
          Add committed changes from the merge base with this revision. Excludes working edits

      --head <REV>
          End revision, defaulting to HEAD

  -h, --help
          Print help
```

## `openctx impact`

```text
Map changed files to affected rules and their inbound links

Usage: openctx impact [OPTIONS]

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --path <FILE>
          Workspace-relative file, including its name. Repeat for more files

      --base <REV>
          Add committed changes from the merge base with this revision. Excludes working edits

      --config <FILE>
          Use this workspace file instead of discovery. Excludes --bundle

      --bundle <DIR>
          Read one OKF root with defaults, bypassing workspace policies

      --head <REV>
          End revision, defaulting to HEAD

      --format <FORMAT>
          Use json for reports or md for pack and get. Omit for mcp and skill print

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze knowledge queries at an RFC 3339 instant. Eval uses case clocks

      --stats
          Print timing and size to stderr on success. Unavailable for mcp

      --no-color
          Disable color in help and argument errors

  -h, --help
          Print help
```

## `openctx propose`

```text
Prepare a read-only review handoff for changed code and cited decisions

Usage: openctx propose [OPTIONS]

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --path <FILE>
          Workspace-relative file, including its name. Repeat for more files

      --base <REV>
          Add committed changes from the merge base with this revision. Excludes working edits

      --config <FILE>
          Use this workspace file instead of discovery. Excludes --bundle

      --bundle <DIR>
          Read one OKF root with defaults, bypassing workspace policies

      --head <REV>
          End revision, defaulting to HEAD

      --code-ref <COMMIT>
          Pin the full code commit for a path-only handoff

      --format <FORMAT>
          Use json for reports or md for pack and get. Omit for mcp and skill print

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze knowledge queries at an RFC 3339 instant. Eval uses case clocks

      --rule <ID>
          Add a rule selected by the reviewer, including a drift finding

      --evidence <FILE>
          Read a proposal-evidence.v1 file, or - for stdin

      --stats
          Print timing and size to stderr on success. Unavailable for mcp

      --expect-snapshot <SHA256>
          Stop if the current knowledge snapshot differs from this digest

      --no-color
          Disable color in help and argument errors

  -h, --help
          Print help
```

## `openctx drift`

```text
Compare committed changes and each rule's last reviewed code revision

Usage: openctx drift [OPTIONS] --base <REV>

Options:
      --base <REV>
          Compare the head against its merge base with this revision

  -C <DIR>
          Resolve file arguments and discovery from DIR

      --config <FILE>
          Use this workspace file instead of discovery. Excludes --bundle

      --head <REV>
          End revision for the comparison and ancestry checks

          [default: HEAD]

      --bundle <DIR>
          Read one OKF root with defaults, bypassing workspace policies

      --repository <NAME>
          Repository identity to associate with this workspace

          [default: workspace]

      --format <FORMAT>
          Use json for reports or md for pack and get. Omit for mcp and skill print

          [possible values: md, json]

      --repo <NAME=DIR>
          Authorize an additional local checkout at its HEAD. Repeatable

      --as-of <INSTANT>
          Freeze knowledge queries at an RFC 3339 instant. Eval uses case clocks

      --expect-snapshot <SHA256>
          Stop if the current knowledge snapshot differs from this digest

      --gate
          Fail on unresolved findings for matched policy roots and prerequisites

      --stats
          Print timing and size to stderr on success. Unavailable for mcp

      --no-color
          Disable color in help and argument errors

  -h, --help
          Print help
```

## `openctx wiki`

```text
Prepare editable documentation without contacting the wiki

Usage: openctx wiki [OPTIONS] <COMMAND>

Commands:
  plan       Build a sorted brief. Check blockers before sharing any page
  draft      Quote the approved ranges and produce a cited wiki-draft.v1
  validate   Check the writer's sections, citations, facts and current publishing eligibility
  reconcile  Compare the last verified baseline, current page and new draft. Emit a proposal only

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --config <FILE>
          Use this workspace file instead of discovery. Excludes --bundle

      --bundle <DIR>
          Read one OKF root with defaults, bypassing workspace policies

      --format <FORMAT>
          Use json for reports or md for pack and get. Omit for mcp and skill print

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze knowledge queries at an RFC 3339 instant. Eval uses case clocks

      --stats
          Print timing and size to stderr on success. Unavailable for mcp

      --no-color
          Disable color in help and argument errors

  -h, --help
          Print help
```

## `openctx wiki plan`

```text
Build a sorted brief. Check blockers before sharing any page

Usage: openctx wiki plan [OPTIONS]

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --spec <FILE>
          Editorial mapping outside the OKF roots

          [default: docs/wiki.toml]

      --config <FILE>
          Use this workspace file instead of discovery. Excludes --bundle

      --permissions <FILE>
          Host-approved audience grants. Omitting the file grants no access

      --bundle <DIR>
          Read one OKF root with defaults, bypassing workspace policies

      --expect-snapshot <SHA256>
          Stop if the knowledge snapshot differs from this digest

      --format <FORMAT>
          Use json for reports or md for pack and get. Omit for mcp and skill print

          [possible values: md, json]

      --page <PAGE>
          Limit the report to this page and its requested locale

      --as-of <INSTANT>
          Freeze knowledge queries at an RFC 3339 instant. Eval uses case clocks

      --locale <LOCALE>
          Locale of the selected page. Supply both flags together

      --stats
          Print timing and size to stderr on success. Unavailable for mcp

      --no-color
          Disable color in help and argument errors

  -h, --help
          Print help
```

## `openctx wiki draft`

```text
Quote the approved ranges and produce a cited wiki-draft.v1

Usage: openctx wiki draft [OPTIONS] --page <PAGE> --locale <LOCALE>

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --spec <FILE>
          Editorial mapping outside the OKF roots

          [default: docs/wiki.toml]

      --config <FILE>
          Use this workspace file instead of discovery. Excludes --bundle

      --permissions <FILE>
          Host-approved audience grants. Omitting the file grants no access

      --bundle <DIR>
          Read one OKF root with defaults, bypassing workspace policies

      --expect-snapshot <SHA256>
          Stop if the knowledge snapshot differs from this digest

      --format <FORMAT>
          Use json for reports or md for pack and get. Omit for mcp and skill print

          [possible values: md, json]

      --page <PAGE>
          Page ID from the editorial mapping

      --as-of <INSTANT>
          Freeze knowledge queries at an RFC 3339 instant. Eval uses case clocks

      --locale <LOCALE>
          Locale listed for the page

      --stats
          Print timing and size to stderr on success. Unavailable for mcp

      --no-color
          Disable color in help and argument errors

  -h, --help
          Print help
```

## `openctx wiki validate`

```text
Check the writer's sections, citations, facts and current publishing eligibility

Usage: openctx wiki validate [OPTIONS] --draft <FILE>

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --spec <FILE>
          Editorial mapping outside the OKF roots

          [default: docs/wiki.toml]

      --config <FILE>
          Use this workspace file instead of discovery. Excludes --bundle

      --permissions <FILE>
          Host-approved audience grants. Omitting the file grants no access

      --bundle <DIR>
          Read one OKF root with defaults, bypassing workspace policies

      --expect-snapshot <SHA256>
          Stop if the knowledge snapshot differs from this digest

      --draft <FILE>
          Candidate wiki-draft.v1 input. Use - for stdin

      --format <FORMAT>
          Use json for reports or md for pack and get. Omit for mcp and skill print

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze knowledge queries at an RFC 3339 instant. Eval uses case clocks

      --stats
          Print timing and size to stderr on success. Unavailable for mcp

      --no-color
          Disable color in help and argument errors

  -h, --help
          Print help
```

## `openctx wiki reconcile`

```text
Compare the last verified baseline, current page and new draft. Emit a proposal only

Usage: openctx wiki reconcile [OPTIONS] --current <FILE> --draft <FILE>

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --spec <FILE>
          Editorial mapping outside the OKF roots

          [default: docs/wiki.toml]

      --config <FILE>
          Use this workspace file instead of discovery. Excludes --bundle

      --permissions <FILE>
          Host-approved audience grants. Omitting the file grants no access

      --bundle <DIR>
          Read one OKF root with defaults, bypassing workspace policies

      --expect-snapshot <SHA256>
          Stop if the knowledge snapshot differs from this digest

      --base <FILE>
          Last verified wiki baseline file. Use - for stdin

      --format <FORMAT>
          Use json for reports or md for pack and get. Omit for mcp and skill print

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze knowledge queries at an RFC 3339 instant. Eval uses case clocks

      --current <FILE>
          Current destination state file. Use - for stdin

      --draft <FILE>
          Candidate wiki-draft.v1 input. Use - for stdin

      --stats
          Print timing and size to stderr on success. Unavailable for mcp

      --create
          Allow a new page only at an explicitly unoccupied destination

      --no-color
          Disable color in help and argument errors

  -h, --help
          Print help
```

## `openctx eval`

```text
Measure retrieval and delivery on fixed JSONL cases

Usage: openctx eval [OPTIONS] --cases <FILE>

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --cases <FILE>
          Read labeled JSONL cases from a file or - for stdin

      --config <FILE>
          Use this workspace file instead of discovery. Excludes --bundle

      --strategy <STRATEGY>
          Evaluate one strategy. Defaults to full. Excludes --compare

          [possible values: full, lexical]

      --bundle <DIR>
          Read one OKF root with defaults, bypassing workspace policies

      --compare
          Run full and lexical on the same cases

      --format <FORMAT>
          Use json for reports or md for pack and get. Omit for mcp and skill print

          [possible values: md, json]

      --gate
          Enforce delivery thresholds and fail on regressions in comparison mode

      --as-of <INSTANT>
          Freeze knowledge queries at an RFC 3339 instant. Eval uses case clocks

      --stats
          Print timing and size to stderr on success. Unavailable for mcp

      --no-color
          Disable color in help and argument errors

  -h, --help
          Print help
```

## `openctx skill`

```text
Manage the optional project-scoped agent Skills

Usage: openctx skill [OPTIONS] <COMMAND>

Commands:
  print    Print the embedded Markdown exactly
  install  Install all Skills in the chosen project directory
  check    Compare installed bytes with this build

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --config <FILE>
          Use this workspace file instead of discovery. Excludes --bundle

      --bundle <DIR>
          Read one OKF root with defaults, bypassing workspace policies

      --format <FORMAT>
          Use json for reports or md for pack and get. Omit for mcp and skill print

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze knowledge queries at an RFC 3339 instant. Eval uses case clocks

      --stats
          Print timing and size to stderr on success. Unavailable for mcp

      --no-color
          Disable color in help and argument errors

  -h, --help
          Print help
```

## `openctx skill print`

```text
Print the embedded Markdown exactly

Usage: openctx skill print [OPTIONS] [SKILL]

Arguments:
  [SKILL]
          Skill to print

          Possible values:
          - workflow: Read project rules for a task
          - author:   Write, retire and validate project rules

          [default: workflow]

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --config <FILE>
          Use this workspace file instead of discovery. Excludes --bundle

      --bundle <DIR>
          Read one OKF root with defaults, bypassing workspace policies

      --format <FORMAT>
          Use json for reports or md for pack and get. Omit for mcp and skill print

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze knowledge queries at an RFC 3339 instant. Eval uses case clocks

      --stats
          Print timing and size to stderr on success. Unavailable for mcp

      --no-color
          Disable color in help and argument errors

  -h, --help
          Print help (see a summary with '-h')
```

## `openctx skill install`

```text
Install all Skills in the chosen project directory

Usage: openctx skill install [OPTIONS] --target <TARGET>

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --target <TARGET>
          Choose the project directory convention used by the client

          [possible values: agents, claude]

      --config <FILE>
          Use this workspace file instead of discovery. Excludes --bundle

      --dry-run
          Preview the Skill files without writing

      --bundle <DIR>
          Read one OKF root with defaults, bypassing workspace policies

      --replace
          Replace modified installations at the owned paths

      --format <FORMAT>
          Use json for reports or md for pack and get. Omit for mcp and skill print

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze knowledge queries at an RFC 3339 instant. Eval uses case clocks

      --stats
          Print timing and size to stderr on success. Unavailable for mcp

      --no-color
          Disable color in help and argument errors

  -h, --help
          Print help
```

## `openctx skill check`

```text
Compare installed bytes with this build

Usage: openctx skill check [OPTIONS] --target <TARGET>

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --target <TARGET>
          Choose the project directory convention used by the client

          [possible values: agents, claude]

      --config <FILE>
          Use this workspace file instead of discovery. Excludes --bundle

      --bundle <DIR>
          Read one OKF root with defaults, bypassing workspace policies

      --format <FORMAT>
          Use json for reports or md for pack and get. Omit for mcp and skill print

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze knowledge queries at an RFC 3339 instant. Eval uses case clocks

      --stats
          Print timing and size to stderr on success. Unavailable for mcp

      --no-color
          Disable color in help and argument errors

  -h, --help
          Print help
```
