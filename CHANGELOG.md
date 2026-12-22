# Changelog

## 0.1.2 (Unreleased)

- Added one-command installation of `openctx-workflow`, `okf-consume` and `okf-generate` with `npx skills add`. The two OKF Skills come from the pinned upstream submodule.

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
