# 0020 · Assert policy coverage at the CLI boundary

Accepted for 0.3.0. Extends [path policies](0005-path-policies.md).

A team may move the worker outside a protected directory or rename its
policy. A required ID or a search hit can still produce a valid packet.
Neither proves that the workspace applied its path rule and trust floor.

Let a trusted host pass one or more `--expect-policy ID` values to `pack`.
Validate each ID and check the existing match map after path resolution and
before reading the bundle. Each named policy must match at least one path.
A valid uncovered request fails with exit 4 and no packet. Existing delivery
checks still have to pass. Never activate an unmatched policy by name.

Keep the assertion outside request JSON so a candidate request cannot
replace the host's expectations. The flag is CLI-only. Other clients can
inspect `requirements.matches` in explained packets. A policy may cover just
one path in a batch, including the old side of a rename. Check each new
destination separately when coverage of every file matters.

Protect both the list of expected policies and the reviewed configuration.
An ID alone cannot detect an edit to a policy's requirements. Pin a reviewed
snapshot for that purpose. Keep behavior tests independent of all three.
