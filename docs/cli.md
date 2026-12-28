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
          Read a specific workspace configuration

      --bundle <DIR>
          Use a single local OKF root with default settings

      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

  -h, --help
          Print help

  -V, --version
          Print version
```

## `openctx add`

```text
Connect a project agent and check the first eligible rule

Usage: openctx add [OPTIONS] <AGENT>

Arguments:
  <AGENT>
          [possible values: codex, claude, opencode, pi]

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --root <DIR>
          Select an existing relative knowledge directory on first setup

      --config <FILE>
          Read a specific workspace configuration

      --empty
          Skip Git evidence on first setup. Existing files are preserved

      --bundle <DIR>
          Use a single local OKF root with default settings

      --no-mcp
          Install the CLI route without MCP

      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --no-hooks
          Skip project hooks

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --dry-run
          Preview all changes without writing files

      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

  -h, --help
          Print help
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


      --config <FILE>
          Read a specific workspace configuration

      --bundle <DIR>
          Use a single local OKF root with default settings

      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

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
          Read a specific workspace configuration

      --bundle <DIR>
          Use a single local OKF root with default settings

      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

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
          Read a specific workspace configuration

      --bundle <DIR>
          Use a single local OKF root with default settings

      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

  -h, --help
          Print help
```

## `openctx init`

```text
Adopt an existing OKF bundle or prepare review drafts from local Git

Usage: openctx init [OPTIONS]

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --root <DIR>
          Select or create a relative OKF directory. Explicit roots skip collection

      --config <FILE>
          Read a specific workspace configuration

      --empty
          Skip Git evidence. Never clear an existing directory

      --bundle <DIR>
          Use a single local OKF root with default settings

      --dry-run
          Preview the selected root, evidence and file changes without writing

      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

  -h, --help
          Print help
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
          Read a specific workspace configuration

      --bundle <DIR>
          Use a single local OKF root with default settings

      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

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
          Read a specific workspace configuration

      --bundle <DIR>
          Use a single local OKF root with default settings

      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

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
          Add paths changed since the merge base with this local revision

      --config <FILE>
          Read a specific workspace configuration

      --bundle <DIR>
          Use a single local OKF root with default settings

      --head <REV>
          End revision, defaulting to HEAD

      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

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
          Read a specific workspace configuration

      --bundle <DIR>
          Use a single local OKF root with default settings

      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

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
          Read a specific workspace configuration

      --bundle <DIR>
          Use a single local OKF root with default settings

      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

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
          [default: 10]

      --all-statuses
          Include retired and filtered records in this audit view

      --config <FILE>
          Read a specific workspace configuration

      --bundle <DIR>
          Use a single local OKF root with default settings

      --retrieval <RETRIEVAL>
          Select a retrieval mode and use v2 output. The default keeps lexical v1 output

          [possible values: lexical, semantic, fallback]

      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --only <ALIAS>
          Restrict selection to this bundle alias. Repeatable

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --min-trust <MIN_TRUST>
          [possible values: unverified, machine-confirmed, human-reviewed]

      --allow-drafts


      --stats
          Print elapsed time and measured output size to stderr

      --allow-stale


      --no-color
          Disable terminal colors

      --path <FILE>
          Workspace-relative changed file. Repeatable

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
          Read a specific workspace configuration

      --only <ALIAS>
          Restrict selection to this bundle alias. Repeatable

      --bundle <DIR>
          Use a single local OKF root with default settings

      --min-trust <MIN_TRUST>
          [possible values: unverified, machine-confirmed, human-reviewed]

      --allow-drafts


      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --allow-stale


      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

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
          Read a specific workspace configuration

      --task <TEXT>


      --bundle <DIR>
          Use a single local OKF root with default settings

      --task-file <FILE>
          Read up to 64 KiB of UTF-8 task text. Use - for stdin

      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --require <ID>
          Require a qualified ID and all of its prerequisites. Repeatable

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --expect-snapshot <HEX>


      --max-bytes <MAX_BYTES>
          Maximum serialized bytes (512..1048576)

      --stats
          Print elapsed time and measured output size to stderr

      --budget <BUDGET>
          Token limit (128..262144). Requires the tokenizer feature

      --no-color
          Disable terminal colors

      --tokenizer <PROFILE>


      --max-items <MAX_ITEMS>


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
          [possible values: unverified, machine-confirmed, human-reviewed]

      --allow-drafts


      --allow-stale


      --path <FILE>
          Workspace-relative changed file. Repeatable

      --role <ROLE>
          Boost relevant concepts for this role

      --explain
          Include scoring signals and matched patterns

      --require-match
          Fail when no concepts match

      --base <REV>
          Add paths changed since the merge base with this local revision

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


      --base <REV>
          Add paths changed since the merge base with this local revision

      --config <FILE>
          Read a specific workspace configuration

      --bundle <DIR>
          Use a single local OKF root with default settings

      --head <REV>
          End revision, defaulting to HEAD

      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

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


      --base <REV>
          Add paths changed since the merge base with this local revision

      --config <FILE>
          Read a specific workspace configuration

      --bundle <DIR>
          Use a single local OKF root with default settings

      --head <REV>
          End revision, defaulting to HEAD

      --code-ref <COMMIT>
          Pin the full code commit for a path-only handoff

      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --rule <ID>
          Add a rule selected by the reviewer, including a drift finding

      --evidence <FILE>
          Read a proposal-evidence.v1 file, or - for stdin

      --stats
          Print elapsed time and measured output size to stderr

      --expect-snapshot <SHA256>


      --no-color
          Disable terminal colors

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
          Read a specific workspace configuration

      --head <REV>
          [default: HEAD]

      --bundle <DIR>
          Use a single local OKF root with default settings

      --repository <NAME>
          Repository identity to associate with this workspace

          [default: workspace]

      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --repo <NAME=DIR>
          Authorize an additional local checkout at its HEAD. Repeatable

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --expect-snapshot <SHA256>


      --gate
          Fail on unresolved findings for matched policy roots and prerequisites

      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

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
          Read a specific workspace configuration

      --bundle <DIR>
          Use a single local OKF root with default settings

      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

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
          Read a specific workspace configuration

      --permissions <FILE>
          Host-approved audience grants. Omitting the file grants no access

      --bundle <DIR>
          Use a single local OKF root with default settings

      --expect-snapshot <SHA256>


      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --page <PAGE>


      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --locale <LOCALE>


      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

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
          Read a specific workspace configuration

      --permissions <FILE>
          Host-approved audience grants. Omitting the file grants no access

      --bundle <DIR>
          Use a single local OKF root with default settings

      --expect-snapshot <SHA256>


      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --page <PAGE>


      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --locale <LOCALE>


      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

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
          Read a specific workspace configuration

      --permissions <FILE>
          Host-approved audience grants. Omitting the file grants no access

      --bundle <DIR>
          Use a single local OKF root with default settings

      --expect-snapshot <SHA256>


      --draft <FILE>


      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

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
          Read a specific workspace configuration

      --permissions <FILE>
          Host-approved audience grants. Omitting the file grants no access

      --bundle <DIR>
          Use a single local OKF root with default settings

      --expect-snapshot <SHA256>


      --base <FILE>


      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --current <FILE>


      --draft <FILE>


      --stats
          Print elapsed time and measured output size to stderr

      --create
          Allow a new page only at an explicitly unoccupied destination

      --no-color
          Disable terminal colors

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


      --config <FILE>
          Read a specific workspace configuration

      --strategy <STRATEGY>
          [possible values: full, lexical]

      --bundle <DIR>
          Use a single local OKF root with default settings

      --compare


      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --gate


      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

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
          Read a specific workspace configuration

      --bundle <DIR>
          Use a single local OKF root with default settings

      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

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
          Read a specific workspace configuration

      --bundle <DIR>
          Use a single local OKF root with default settings

      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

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
          [possible values: agents, claude]

      --config <FILE>
          Read a specific workspace configuration

      --dry-run


      --bundle <DIR>
          Use a single local OKF root with default settings

      --replace
          Replace modified installations at the owned paths

      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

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
          [possible values: agents, claude]

      --config <FILE>
          Read a specific workspace configuration

      --bundle <DIR>
          Use a single local OKF root with default settings

      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

  -h, --help
          Print help
```
