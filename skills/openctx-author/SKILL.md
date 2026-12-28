---
name: openctx-author
description: Create, update, retire or validate project rules in an Open Knowledge Format bundle that openctx reads. Use when a rule, policy or procedure must be written down, corrected, replaced or checked. Use openctx-workflow to find and apply existing rules.
compatibility: A host with shell access to openctx 0.3 and write access to the bundle.
---
# Write project rules

For a first rule, inspect available tests, the README and decision records.
Cite the test name and lines for one required behavior. Explain it in one
sentence and identify the narrowest affected path. Check for an existing rule
before proposing one draft. Flag uncertainty. Without evidence ask the team
which behavior to protect. Never invent examples inside a real bundle.

1. Find bundle roots in .openctx/config.toml or the legacy openctx.toml.
   Inspect Evidence drafts against the cited revision before proposing rules.
   If the file is missing, preview
   openctx add with the intended agent and --dry-run and ask before running it. Look for an existing rule with
   openctx search and --all-statuses. Update that rule instead of adding another.
2. Write one rule per Markdown file. Avoid the reserved names index.md and log.md.

   ```markdown
   ---
   type: Rule
   status: draft
   title: Refund windows
   description: How fast cleared funds go back to the customer.
   x-openctx-paths: ["src/refunds/**"]
   x-openctx-requires: ["/rules/journal.md"]
   x-openctx-owner: payments
   ---
   Return cleared funds within seven days.
   ```

   - type is mandatory. A file without it is not a rule.
   - x-openctx-paths lists globs of the code that the rule governs. Paths start at
     the workspace directory. A reviewed workspace policy may also require the rule.
   - x-openctx-requires lists rules that must always arrive together with this one.
   - x-openctx-roles lists roles that should see the rule earlier.
   - title, tags and the body are searched as text. Use the words of a typical task.
3. State only what a source supports and list it in sources. Ask when a fact is
   unknown. Never add a verified entry for your own text. Record a human: entry only
   when that person confirmed the content and gave you the identifier to use.
4. Keep a rule short enough to arrive whole. Split unrelated obligations into files.
5. Mark unfinished text with status: draft. To retire a rule, keep its file, set
   status: deprecated and point superseded_by to the replacement. Set stale_after
   only for a known review date. By default openctx leaves out drafts and stale rules
   and answers a retired name with its replacement.
6. Run openctx check --strict. Fix each error and explain each warning that stays.
   Preview drafts with openctx pack --allow-drafts --require ID --path FILE.
   After approval repeat with --path FILE alone and confirm the rule arrives whole. Run openctx impact with --path set to the rule file and review each rule
   that depends on it.
7. Describe the code on the main branch. When a rule follows from a code change,
   update it after that change is merged, in a separate pull request or a later CI
   step. Leave the edit for human review.

## Propose from implementation evidence

- Run openctx propose with --base and --head after the implementation lands.
  For the first draft use --path. Supply --code-ref for a known full commit.
  Save the JSON report outside the roots. A path match establishes review scope.
- Inspect authorized tests, the diff, ADRs, benchmarks and decision notes.
  Cite a label, path and inclusive source lines for each decision. Record
  contrary evidence and rejected alternatives. Send a proposal-evidence.v1
  file through --evidence using the exact snapshot, paths and code revision.
  Resolve conflicts with the owner. A reviewer can override the action with
  a cited reason. Stop on changed inputs. Never copy session transcripts.
- On a separate review branch create a draft at a free ID. Keep the existing
  stable file intact until approval. Preserve unknown fields when amending.
  Remove old verification from changed claims. Confirm the proposed draft
  using --allow-drafts and --require, then repeat strict checks and the
  targeted pack with ordinary policy after approval. Keep the patch private
  until authorized. Never publish or approve it yourself.
