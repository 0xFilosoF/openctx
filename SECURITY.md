# Security

## Reporting

Send a minimal synthetic reproduction privately through [GitHub private vulnerability reporting](https://github.com/0xFilosoF/openctx/security/advisories/new). If that channel is unavailable, contact the [repository owner](MAINTAINERS.md) through a private channel listed on their profile or request a private reporting channel in a public issue without disclosing details. Include the affected build, platform, expected behavior and observed boundary violation. Omit real secrets and private documents.

The unreleased main branch is the current remediation target. After publication the newest 0.1.x patch is supported until superseded by a new minor release. A maintainer should reproduce the issue privately, agree on a disclosure window and coordinate a patch, regression test and advisory.

## Boundaries

Treat workspace files, YAML, Markdown, task text, revisions and Git filenames as untrusted. Trust the installed executable, local toolchain, explicit caller inputs and OS credentials. Inspect unfamiliar projects before running code or enabling agent permissions.

Bundle walks use directory handles and no-follow opens, skip hidden and special files and enforce resource limits. A mutable checkout can still change after validation. For reproducible decisions use an immutable checkout, a fixed evaluation instant, matching code and a pinned snapshot.

Ordinary queries neither run commands from documents nor contact a network. An explicit code comparison invokes the local Git binary with bounded output and a deadline. Use a trusted PATH. The CLI has no daemon or user isolation layer. Use separate configurations and process permissions for callers with different access.

Only share reviewed packets with authorized destinations. The source citation is sanitized, but verbatim evidence and arbitrary metadata can still contain secrets or manipulative instructions. Markdown fencing prevents active presentation in standard renderers. It cannot guarantee model obedience. No role, trust label or snapshot digest grants access or proves an assertion.
