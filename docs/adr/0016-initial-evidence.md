# 0016 · Collect local evidence on first setup

A new workspace should show reviewers where project behavior is documented.
Existing decisions belong to their authors. A commit can also be reverted.
Start with draft Evidence records. Leave interpretation, scope and approval
to a reviewer. A model and a full history export are both optional.

Use the nearest workspace or Git boundary, including linked worktrees.
Put the configuration in `.openctx/config.toml` and new knowledge in
`.openctx/knowledge/`. Keep client receipts outside the bundle. Continue
to read legacy layouts. Require an explicit selection on ambiguity.
Use one confined write plan with rollback for the config, drafts and
optional client installation. Skip collection on repeat setup, adoption,
explicit roots or `--empty`. A preview plans the same writes at the same HEAD.

Inspect tracked paths at a pinned HEAD and at most 1,000 non-merge commits
with additions or modifications. Flag shallow history and truncation.
Ignore bulk changes above 32 surviving paths or eight recognized implementation
files for associations. Cite the narrowest joint change, preferring the newest
on ties. See [scoped collection](0019-scoped-collection.md). Retain up
to eight co-changed implementation paths with commit references per item.
Select at most twelve sources by kind, presence of associations, frequency
and path. Prefer glossaries, decisions, agent instructions, tests and guides
in that order. This heuristic can miss important files, especially in large
repositories. Association alone establishes no obligation.

Record paths, digests and revision IDs. Include a bounded index of simple
test declarations with line numbers where recognized. Keep source bodies,
commit messages, identities, sessions and uncommitted changes out of the
drafts. Paths and declaration names can themselves be sensitive. Review
before sharing. The Git adapter disables fetching and limits subprocess
output to 8 MiB each with a shared ten-second deadline.

The synthetic worktree test produces the same three drafts through init
and add, excludes uncommitted changes and delivers zero ordinary matches
until review. The frozen retrieval corpus stays unchanged. New report
fields are optional in v1. Roll back with the legacy config location and
the original bundle roots. Review generated files individually before removal.
