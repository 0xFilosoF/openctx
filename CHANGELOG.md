# Changelog

## 0.3.0

### Added

- First setup collects review drafts from local Git. Preview with `init --dry-run` or skip collection with `init --empty` and `add AGENT --empty`.
- `init --path FILE` adds missing references for a specific module, including in an initialized project. Setup distinguishes eligible knowledge from draft evidence and suggests a review task.
- New workspaces use `.openctx/config.toml` and `.openctx/knowledge/`. Legacy configurations and existing OKF bundles stay in place.
- Use the literal source_path of imported code_file concepts as optional file evidence. Check reports the number of concepts with path hints.
- MCP examples show valid file arguments and give targeted corrections for common pack mistakes.
- A guide to choosing between linked documentation, session recall and mandatory rules includes a runnable delivery check.

### Changed

- Both packaged examples now use `.openctx/config.toml` and `.openctx/knowledge/`. Moving the delivery bundle changes its citation paths and snapshot ID. The rule IDs stay the same.
- Clarify flag scope in help. Explicit byte or token limits replace an inherited budget in the other unit. Reject simultaneous byte and token flags and `index build --as-of`.
- Setup distinguishes a successful local lookup from client use and flags a missing or different executable on PATH.
- Empty MCP lookups explain draft filtering when relevant. The reader and author Skills connect reviewed rules to independent behavior checks.
- Measure a persistent MCP session alongside fresh CLI processes and a reused Rust index. Test linked native documentation separately from inline guidance.
- Check path policy IDs and dependencies before delivery. A missing, filtered or empty required rule degrades local readiness and fails strict checks.
- Resolve verification at request time, including in reusable indexes. Later reviews cannot raise earlier trust.
- Require full delivery of every labelled mandatory concept in the evaluation gate.
- `pack --expect-policy ID` lets CI reject a lookup if an expected workspace policy fails to match the supplied paths.
- Compare paired, first-pass implementation outcomes with `scripts/trial_quality.py`. Delivery and resource measurements alone cannot qualify a result.

### Fixed

- Repeating `add` upgrades unmodified Skills installed by 0.2.0 when `.openctx/clients.json` confirms ownership. Preview with `openctx add claude --dry-run`. Edited files remain protected.
- Cite the narrowest joint change for each pair of files and ignore broad code rewrites when collecting evidence. A later formatter run could mask the commit that added a regression test.
- Preserve repository-relative source links for scoped setup inside a monorepo. Reject config paths as bundle roots and let authorized authors inspect the original draft under strict delivery limits.
- Respect server and project trust requirements in draft guidance. Refer expired drafts to the owner.
- Reject inconsistent first-pass counts and incomplete comparisons. Test both packaged Skills from an isolated archive build.

## 0.2.0

### Added

- Optional workspace policies require complete rules and a minimum trust level for matching paths. Use `pack --explain` to see their origins.
- A read-only local `openctx mcp` server offers pack, search, get and impact over stdio.
- `add`, `remove` and `status` manage project-local settings and both Skills for Codex, Claude Code, OpenCode and pi. Use `--dry-run` to inspect writes. Codex and Claude Code can run the pre-edit fallback.
- A contributor trial runner measures evidence delivery across five arms and accepts a private, independently scored session driver.
- Evaluation distinguishes ID coverage, full text and unobserved application.
- `propose` prepares a read-only handoff for cited decisions, alternatives and reviewer overrides.
- `drift` compares the PR and each reviewed code anchor, with an opt-in gate for protected rules.
- `wiki plan`, `wiki draft` and `wiki validate` prepare audience-specific briefs and check cited reader copy.
- `wiki reconcile` proposes three-way Markdown patches, preserves editor sections and blocks ambiguous or withdrawn content.
- `--retrieval fallback` tries optional vector discovery once when text has no eligible direct matches. The contributor trial can compare this route as an optional sixth arm.
- The optional `semantic` feature supports an offline E5 index, explicit cosine search and v2 routes with supporting source ranges. Existing requests keep their lexical defaults.

### Changed

- The reader Skill requests evidence before work in a new scope. The author Skill starts with a sourced draft and explicit uncertainty. Back up hand edits before replacing a 0.1 installation.

## 0.1.2

### Upgrading from 0.1.1

Install the CLI with `cargo install openctx --version '=0.1.2' --locked`. Append `--features tokenizer` if you use token budgets.

Check consumers that require `outcome` to be `ok`. A packet with an excerpt now reports `partial` even when every requested rule is present. Use each item's `excerpt` flag to identify shortened rules.

If you installed the bundled workflow, run the check for your project. Exit code 7 means a Skill is missing or differs from this build. Back up any local edits before replacing the files.

| Project directory | Check installed Skills | Update both Skills |
| --- | --- | --- |
| `.agents/skills` | `openctx skill check --target agents` | `openctx skill install --target agents --replace` |
| `.claude/skills` | `openctx skill check --target claude` | `openctx skill install --target claude --replace` |

### Added

- The new `openctx-author` Skill helps agents create, retire and validate rules. Preview it with `openctx skill print author`.
- `search` and `impact` report excluded malformed files in the optional `warnings` array. The updated v1 schemas also cover impact reports embedded in `check`.
- A guide to [publishing approved rules from Git to Wiki.js](https://github.com/0xFilosoF/openctx/blob/main/docs/wikijs.md).

### Changed

- [`lexical-v2`](https://github.com/0xFilosoF/openctx/blob/main/docs/adr/0004-sentence-queries.md) ignores common English function words in queries and matches regular plurals to singulars. Exact names and rules matching changed paths take priority over text matches. Excerpts favor sections with rarer query terms.
- `--base` compares changes from the Git merge base, excluding later commits on the base branch.
- `openctx skill install` and `npx skills add 0xFilosoF/openctx --skill '*' --copy` install the same two Skills, `openctx-workflow` and `openctx-author`. Both use the Rust CLI without Python. The repository no longer lists the upstream `okf-consume` and `okf-generate` Skills for installation.
- `openctx-workflow` reads the default Markdown packet and checks for excerpts.
- Runtime dependencies now allow compatible SemVer updates. `Cargo.lock` retains the tested dependency versions.

### Fixed

- An exact match on a retired title or tag now leads to its replacement.
- `impact` lists rules that depend on a changed rule through `x-openctx-requires` and reports a changed malformed rule as unresolved.
- `get` explains why a concept is unavailable and keeps the words around a URL in metadata.

## 0.1.1

- Documented the public Rust API and internal modules. Added tested examples for selecting evidence, handling request errors and inspecting the CLI.
- Moved the standalone `app`, `eval`, `index` and `skill` modules into single source files. CLI behavior, public Rust paths and v1 wire formats are unchanged.

## 0.1.0

### Added

- A Rust 2024 CLI and library for reading local OKF 0.3 workspaces.
- Deterministic lexical-v1 ranking with path, role, trust and graph signals.
- Auditable JSON and Markdown packets with mandatory dependencies, snapshot checks, byte budgets and optional offline cl100k_base metering.
- Git impact analysis, strict checks, evaluation reports, v1 schemas and an optional project workflow Skill.
- A pinned contributor comparison suite and synthetic evaluation fixtures.

### Requirements and limitations

Building the CLI requires Rust 1.94 or newer. Token budgets require the optional `tokenizer` feature. The bundled Skill has automated installation checks. Discovery and routing in individual agent clients remain untested.
