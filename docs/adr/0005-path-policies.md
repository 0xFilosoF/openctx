# 0005 · Mandatory evidence for changed paths

Accepted for 0.2.0.

A path bonus can lose a rule at the budget boundary. A wrapper that appends
`--require` would have to reimplement path normalization and Git comparison for
each client. Resolve the union in the pack request shared by CLI, library, MCP
and evaluation. Leave standalone search, get and impact unchanged.

```toml
[[policies]]
id = "delivery"
paths = ["src/delivery/**"]
require = ["local:rules/retry"]
min_trust = "human-reviewed"
```

Policy IDs follow the alias grammar. Each list has 1–64 entries. The optional
minimum defaults to unverified. Any glob can trigger the entire policy.
Match case-sensitive workspace paths after flag overrides and union with
both sides of committed renames. With a match, take the highest minimum of
the workspace, the caller and every matched policy. Apply it to the whole
packet. The existing required group checks cover scope, replacements,
dependency cycles and complete delivery. Explanations include a sorted map of
policy IDs to matching paths and a map of required IDs to origins. The
additional `requirements` field is optional in the open packet.v1 contract.
All bytes including explanations count toward the budget.

Before adoption the delivery example returns an optional unverified rule.
New workspaces put this policy in `.openctx/config.toml` and the rule in
`.openctx/knowledge/rules/retry.md`. The 0.2 fixture keeps its original paths.
Try `openctx -C fixtures/policy pack --path src/delivery/send.rs --explain`
to observe exit 4. In a disposable copy replace `knowledge/rules/retry.md` with
`reviewed.md` and repeat. The synthetic review now admits a complete mandatory
rule. No policy means no new snapshot fields and no change to the original
golden or frozen retrieval cases. An edited policy changes the snapshot, so
reusing the previous digest fails with exit 6.

A packet proves delivery. Test the change and review whether the author
followed each rule. For protected CI use a trusted checkout of configuration
and reviewed knowledge. Supply candidate filenames separately with repeated
`--path` arguments, including both names on moves. Never let a candidate edit
the policy or select the configuration used to judge itself. The host must
restrict roots, flags and Git history. Remove the policy tables and refresh
handoffs to roll back.
