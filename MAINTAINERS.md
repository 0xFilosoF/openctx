# Maintenance

The repository owner [@0xFilosoF](https://github.com/0xFilosoF) is the initial contact for triage, disclosure handling, OKF pin review, schema ownership and release coordination. Ownership paths are listed in [.github/CODEOWNERS](.github/CODEOWNERS). Confirm registry ownership separately before release.

Require the test matrix, contracts, pin, artifact and safety checks on main. Require an independent review when another maintainer is available. Restrict changes to release credentials and require approval for the crates-io environment. Repository protection, private reporting and registry identity are administrator settings and must be verified before first release.

Review dependency changes separately for Cargo, Actions and the OKF submodule. Keep automatic merging disabled for pin updates. Use the [release checklist](docs/release.md) and record handoffs or changes to maintainer responsibilities here.
