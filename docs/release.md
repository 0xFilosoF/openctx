# Release checklist

The working tree is a source preview. No registry or client claim follows from a local build.

1. Confirm GitHub ownership, registry availability and intended package identity. Check for an existing executable on PATH. If the registry name is unavailable, confirm `openctx-cli` separately and update the package name and installation examples together. The binary and repository remain `openctx`.
2. Verify branch protection, required reviews, the private disclosure channel and the protected `crates-io` environment with an independent reviewer where available. Confirm that only the trusted release workflow can obtain a registry token. Do not enable automatic merges or use unreviewed PR code with release credentials.
3. Run the entire CI matrix against the proposed commit. Record the Cargo.lock diff, license audit, checksums, third-party notices, supported Rust version, OKF commit, ranking revision, wire versions, fixture hashes and benchmark changes. Reproduce the [isolated comparison](../compat/README.md), review any divergence, and check the held-out report. Record client versions, failures and limitations.
4. In a clean checkout run the commands below. Inspect the package listing against the allowlist. Check that the generated crate installs offline without the reference checkout and the packaged example and Skill match source. Keep the release blocked if these checks fail.
5. For initial publication use an approved maintainer flow if trusted publishing is unavailable. Otherwise dispatch the reviewed release workflow with the complete main commit ID and approve the protected environment only after reviewing all checks. Publish once. Tag the same revision as `v0.1.0` and publish reviewed notes with installation and upgrade guidance.
6. Verify `cargo install openctx --version 0.1.0 --locked` in fresh CI. Check the version and run the packaged examples and both Skill checks. For a faulty version, disclose the impact, document a known-good install command, yank if appropriate, and release a corrected version. Never replace a published archive.

```sh
cargo fetch --locked
cargo package --locked --list
cargo package --locked
cargo publish --dry-run --locked
scripts/artifact.sh
```
