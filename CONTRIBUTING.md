# Contributing to openctx

Start with the [technical specification](docs/technical-specification.md), [architecture decisions](docs/adr/) and [command reference](docs/cli.md). Use English for project-owned content. Keep quoted UTF-8 data intact. Use synthetic material in fixtures, screenshots and reports.

## Development

The pinned contributor toolchain is Rust 1.94.0 with Clippy and rustfmt. Ordinary builds and tests need only Cargo and its locked dependencies. Git tests use temporary repositories and skip the committed-diff portion when Git is unavailable.

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps --all-features --document-private-items
cargo test --locked
cargo test --locked --all-features
cargo build --locked
cargo run --locked --example generate -- target/generated
diff -ru schemas/v1 target/generated/schemas/v1
diff -u docs/cli.md target/generated/docs/cli.md
scripts/verify.sh
```

Open `target/doc/openctx/index.html` to review the documentation. Use `//!` for module responsibilities and `///` for item contracts and examples. The second documentation build includes internal modules. Run `cargo test --locked --doc` to check the examples.

Use a single `name.rs` file for a module with no separate child files. Keep `name/mod.rs` for directories that group multiple source files. Update the [package allowlist](compat/package-files.txt) when moving source files.

The generator also writes Bash, Fish, PowerShell and Zsh completions under `target/generated/completions`. Review generated diffs, then copy changed contracts and help into the source tree. The verification script uses Python 3 and standard Unix tools for contributor checks. See [evaluation](docs/evaluation.md) and [OKF maintenance](compat/README.md) for additional jobs.

## Change review

- Open an issue for user-visible changes. Link the issue in a focused pull request with a Conventional Commits title. Include a regression test and update the changelog.
- Explain each dependency and review its transitive graph. Use registry releases, preserve the locked minimum Rust build, and run `cargo audit` and `cargo deny check`. Record any policy exception with an owner, issue, reason and expiry.
- Add an ADR for a wire change, eligibility or ranking change, minimum compiler change, behavior-changing upstream pin, or new runtime dependency. Include alternatives, corpus results and rollback steps.
- Keep command names, documented exit codes and v1 field meanings stable in 0.1.x. Deprecate flags with migration guidance. Assign a new schema ID to breaking wire changes. Version ranking separately.
- Ask an independent maintainer to review when available. Resolve all required checks before merge. Follow the [code of conduct](CODE_OF_CONDUCT.md).

Never paste private bundles, tokens, full task transcripts or undisclosed security issues into a public report. Follow [security reporting](SECURITY.md) for sensitive findings.
