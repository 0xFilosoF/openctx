# 0019 · Collect evidence for named files

A repository-wide sample can fill all twelve slots with unrelated decisions.
Keep the bounded [first setup](0016-initial-evidence.md) and give a maintainer
an explicit way to investigate a file later. Increasing the global limit
would still let busy areas dominate. Publishing generated text as stable
would mistake a relationship in Git for an approved decision.

`init --path FILE` accepts up to twelve distinct normalized workspace paths.
Use supported source files, tests and conventional documentation at HEAD.
Exclude configured knowledge roots. Each direct input gets a reference.
Fill remaining slots with tests or docs that changed alongside the named
implementation files in a non-bulk commit. Favor smaller changes, then
source kind and joint frequency. Cite the narrowest joint change for each
implementation, preferring the newest on a tie. Skip implicit links from
commits that touch more than eight recognized implementation files before
filtering by scope. Such a change exceeds the per-record association limit
and can make unrelated tests appear relevant. Explicit paths still work.
Prefer conventional matching test names
when those signals tie. A filename alone cannot create a link. No source body or commit message is copied.

Include tracked CLAUDE.md and AGENTS.md as instruction references. Keep their
bodies out of generated drafts. Reject roots inside either reserved config
path before staging files. For local authors the review step points at the
original Evidence record. This audit view is independent of packet budgets
and review levels. Ordinary delivery after approval still uses those checks.

The report adds optional counts and a review instruction to `init.v1`.
For an explicit selection, `collection.paths` records the normalized scope.
`selected` includes new and byte-identical references. `added` counts planned
creations. `preserved` identifies differing files left in place, including
earlier revisions. No reference is refreshed implicitly. Check current
sources before approving a rule. The readiness count uses the same lookup
check as `status`. When that check fails, the count is null.

The default target is `.openctx/knowledge`. Adding references to another
store requires explicitly naming it. Block writes when the store would
make drafts visible by default. Validate additions against workspace limits
and stage all creates in the existing no-clobber transaction. A preview
performs the same checks. First setup uses the same association filter. Repeat setup\nstill preserves prior selections. `add` continues to collect only on first setup.

The CLI tests cover a full global sample, narrowly co-changed tests,
untracked paths, preview, scoped repeats, aliases, limits, and review.
Selection does not change packet ranking or the held-out retrieval cases.
For rollback stop supplying `--path` to init. Review newly added references
individually and keep any maintained or previously existing files.
