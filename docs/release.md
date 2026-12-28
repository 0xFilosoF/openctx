# Release checklist

During development, set the next version in `Cargo.toml` and keep the `openctx` entries in `Cargo.lock` and `fuzz/Cargo.lock` in sync. Mark the matching changelog section `(Unreleased)`. Merging into `main` runs CI. Publishing requires a separate manual workflow.

When preparing the release PR, remove `(Unreleased)` from that section. For version `0.3.0` use `release/0.3.0` and tag `v0.3.0`. Verify that both lockfiles and the changelog match the stable manifest version. Merge the release PR and record the full SHA of the resulting `main` commit.

1. Confirm GitHub ownership, registry availability and intended package identity. Check for an existing executable on PATH. If the registry name is unavailable, confirm `openctx-cli` separately and update the package name and installation examples together. The binary and repository remain `openctx`.
2. Verify branch protection, required reviews, the private disclosure channel and the protected `crates-io` environment with an independent reviewer where available. Confirm that only the trusted release workflow can obtain a registry token. Do not enable automatic merges or use unreviewed PR code with release credentials.
3. Run the entire CI matrix against the proposed commit. Record the Cargo.lock diff, license audit, checksums, third-party notices, supported Rust version, OKF commit, ranking revision, wire versions, fixture hashes and benchmark changes. Reproduce the [isolated comparison](../compat/README.md), review any divergence, and check the held-out report. Record client versions, failures and limitations.
4. In a clean checkout of that commit, run the commands below. The artifact check needs `jq`. It reads the version from Cargo metadata, checks the archive against the allowlist, installs offline and verifies the CLI version, OKF pin, example, Skills, model-free fallback and reversible setup. Keep the release blocked if these checks fail.
5. The first publication requires a maintainer API token. For subsequent releases, configure [Trusted Publishing](https://crates.io/docs/trusted-publishing) for `release.yml` and the protected `crates-io` environment. Run **Reviewed registry release** on `main` with the full reviewed SHA in `commit`. Approve the deployment only after reviewing all checks. Publish once.
6. Verify the exact version in fresh CI with `cargo install openctx --version "=$VERSION" --locked`. The workflow passes the verified version from preflight to the smoke test. Check the version, packaged examples and Skill. Tag the same revision as `v<VERSION>` and publish reviewed notes with installation and upgrade guidance. For a faulty version, disclose the impact, document a known-good install command, yank if appropriate, and release a corrected version. Never replace a published archive.

Run the optional [client transports](workflow.md#isolated-client-transport-check),
[offline model comparison](semantic.md#offline-job) and [disposable Wiki.js job](wiki.md#optional-isolated-site-job)
only in separately provisioned environments. Record exact versions, test
conditions, limitations and any skipped jobs. Keep historical [agent trials](trials.md)
with their authorized host. Ordinary CI needs none of those inputs.

```sh
cargo fetch --locked
cargo package --locked --list
cargo package --locked
cargo publish --dry-run --locked
scripts/artifact.sh
```
