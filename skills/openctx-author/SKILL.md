---
name: openctx-author
description: Create, update, retire or validate project rules in an Open Knowledge Format bundle that openctx reads. Use when a rule, policy or procedure must be written down, corrected, replaced or checked. Use openctx-workflow to find and apply existing rules.
compatibility: A host with shell access to openctx 0.3 and write access to the bundle.
---
# Write project rules

Start with applicable CLAUDE.md and AGENTS.md instructions. Follow the
project's GLOSSARY.md and linked ADRs. Cite existing decisions in place.
Never copy them into OKF automatically. For a first rule, cite the test name and
lines for one required behavior and identify the narrowest affected path.
Ask the team about missing evidence. Never invent examples in a real bundle.

1. Find bundle roots in `.openctx/config.toml` or the legacy `openctx.toml`.
   New projects use `.openctx/knowledge/`. Follow the configured root when
   adopting existing Markdown. Keep generated references in `review/`.
   Inspect Evidence drafts against the cited revision before proposing rules.
   If the configuration is missing, preview openctx add with the intended
   agent and --dry-run and ask before running it. With local audit
   permission, use `openctx search TERM --all-statuses`. Use Review as
   the term for collected references. If a rule exists, revise it on a
   review branch.
2. Write one rule per Markdown file, for example
   `.openctx/knowledge/rules/refunds.md` in a new project. Avoid the reserved
   names index.md and log.md.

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
3. State only what a source supports and list it in sources. Separate observed
   behavior from a new team decision. Give a test input, expected result and
   an edge case the implementation must handle. Ask when a fact is unknown.
   For a claim about a change, compare the affected lines with the parent
   revision and today's code. Distinguish behavior that already existed
   from the part the commit changed. If history is incomplete, describe
   only the current behavior that you can demonstrate.
   Never add a verified entry for your own text. Record a human: entry only
   when that person confirmed the content and gave you the identifier to use.
4. Keep a rule short enough to arrive whole. Split unrelated obligations into files.
5. Mark unfinished text with status: draft. To retire a rule, keep its file, set
   status: deprecated and point superseded_by to the replacement. Set stale_after
   only for a known review date. By default openctx leaves out drafts and stale rules
   and answers a retired name with its replacement.
6. MCP is read-only. Save the Markdown through the authorized host. An
   openctx_get NO_MATCH for a draft is expected under the default policy.
   Run `openctx check --strict` locally. Fix draft errors and report
   unresolved findings.
   For an authorized draft review, preview the qualified ID with
   `openctx pack --allow-drafts --require ID`. A separate CLI process
   does not inherit the MCP trust floor. Respect host restrictions and
   refer blocked previews to the owner. Never lower trust or self-approve.
   After approval repeat `openctx pack --path FILE --format json` using an
   affected code file and ordinary policy. Verify the expected ID and full
   text without forcing inclusion. Run openctx impact with --path set to
   the rule file and review each rule that depends on it.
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
  Remove old verification from changed claims. Follow the checks in step 6.
  Keep the patch private until authorized. Never publish or approve it yourself.
