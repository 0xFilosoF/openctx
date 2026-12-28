# Review implementation evidence

## Propose

In a new project, `.openctx/config.toml` selects `.openctx/knowledge/`.
The rule `local:rules/retry` below lives at `.openctx/knowledge/rules/retry.md`
with that layout. For an existing bundle follow its configured root.

```sh
openctx propose --base origin/main --head HEAD --format json
openctx propose --path src/delivery/send.rs --format json
```

[proposal.v1](../schemas/v1/proposal.v1.json) lists direct matches, inbound references, policy obligations, explicit `--rule` selections, suggested owners and open questions. Paths alone give a review scope. Pending evidence uses `no_change` with `needs_evidence`. A path-only request has a null code revision unless the host supplies `--code-ref` with a full lowercase commit ID. A Git comparison captures the actual base and head. Keep the local knowledge snapshot and evaluation time with the handoff.

After the implementation lands, the author Skill inspects the authorized diff, tests, ADRs, benchmarks and decision notes. A reviewer checks the cited lines at the pinned revision. For a first rule start with one behavior required by a named test. Search existing rules, including drafts, before choosing a free qualified ID. If evidence is missing, ask the owner which behavior to protect.

The following synthetic example records a no-op refactor. Prepare the cited test in the authorized project first. The CLI validates reference structure, scope and input identity. Only the reviewer can establish that a source actually supports the statement. The CLI never opens paths in citations, runs tests from documents or writes a bundle.

```sh
openctx propose --path src/delivery/send.rs --code-ref "$(git rev-parse HEAD)" \
  --format json > "$PRIVATE/scope.json"
jq '{schema:"proposal-evidence.v1",snapshot_id,code_ref,paths,decisions:[
  {id:"local:rules/retry",action:"amend",claim:"Keep the original event ID.",
   citations:[{kind:"test",path:"tests/retry.rs",lines:[13,20],label:"same_event_id"}],
   contrary:[{citation:{kind:"adr",path:"docs/alternatives.md",lines:[4,8],label:"New IDs"},
              disposition:"rejected",reason:"The team rejected generating another ID."}],
   review:{action:"no_change",reason:"The refactor preserves the tested behavior.",
           citations:[{kind:"diff",path:"src/delivery/send.rs",lines:[22,28],label:"Extract helper"}]}}
]}' "$PRIVATE/scope.json" > "$PRIVATE/evidence.json"
openctx propose --path src/delivery/send.rs --code-ref "$(git rev-parse HEAD)" \
  --evidence "$PRIVATE/evidence.json" --format json
```

Use [proposal-evidence.v1](../schemas/v1/proposal-evidence.v1.json). Supply one decision per ID. Citations use inclusive positive line numbers. Duplicates collapse. Record unresolved counterevidence with `disposition` set to `unresolved`. Resolve a `conflict` with the owner before drafting. Changing a decision requires a reason and citations. A different snapshot, commit or set of paths requires a refreshed handoff (exit 6). Use `--expect-snapshot` when resuming an earlier scope. A null commit cannot detect a change to code with the same paths.

## Patch and approval

Prepare a separate knowledge branch. For `create` and `amend`, keep a proposed rule in draft and keep any stable original separate until approval. Preserve unknown OKF fields, remove obsolete verification, and cite the decision. For `retire` specify the same-bundle replacement ID, check the proposed replacement first, then link it with `superseded_by` upon approval. For `no_change` keep the existing rule. Never carry verification over to a changed claim. A maintainer checks status, sources, trust, replacement links and the actual diff. Approval and pull requests stay with the host.

```sh
openctx check --strict
openctx pack --allow-drafts --require local:rules/retry --path src/delivery/send.rs --format json
```

A protected trust floor can correctly reject an unreviewed draft. Keep the floor and have the maintainer verify the rule. Repeat the strict check and targeted pack under ordinary policy before merging. For replay of a reviewed patch in a clean checkout, skip it when `git apply --reverse --check` succeeds. Otherwise require a successful forward check and stop on conflicts. The [disposable example](../scripts/check-proposal.sh) applies an approved synthetic change twice and verifies one concept and two identical packets.

## Code drift

```sh
openctx drift --base origin/main --head HEAD --format json
openctx drift --base origin/main --repository service --repo payments=../payments --gate
```

Record a full reviewed code commit and the repository identity on the rule. Use a valid source reference and the team's actual review record. The example uses a synthetic commit. A timestamp alone cannot identify code.

```yaml
x-openctx-owner: payments
x-openctx-paths: ["src/delivery/**"]
x-openctx-reviewed-code:
  repository: workspace
  commit: "0123456789abcdef0123456789abcdef01234567"
sources:
  - resource: "urn:decision:retry-1"
```

The main checkout uses the alias `workspace` unless the operator chooses another name. Only `--repo NAME=DIR` authorizes an additional Git root. It must contain a .git entry. Its HEAD is resolved once. The CLI never treats an alias as a path or fetches missing history. Supply up to 16 secondary checkouts. Each Git call has an 8 MiB stdout limit. The history pass shares a 30-second deadline, allows 256 distinct review anchors per repository and caps the tree and aggregate paths per repository at 250,000. Each individual diff retains the 10,000 path limit.

[drift.v1](../schemas/v1/drift.v1.json) records the knowledge snapshot, evaluation time, each authorized head, current PR paths from the merge base and a separate cumulative diff per reviewed anchor. Both sides of a rename count. A removed file can leave a glob without any targets. The report includes owners, source hashes and lines, evidence references, one reverse hop and a next step. A policy protects its roots, replacements and prerequisites. Matching policy paths also identify changes to protected rules without their own globs. A rule reviewed against another repository uses that repository's paths for cumulative checks.

| State | Interpretation |
| --- | --- |
| `clean` | An available anchor and source support a review with no outstanding finding. A re-review at the current code head can clear an earlier change. |
| `review_needed` | Inspect changed code, dependencies, expired evidence or insufficient trust. Only a separate test or reviewer can establish contradiction. |
| `unknown` | Missing review evidence or anchor, unavailable history or checkout, or diverged history. Restore context and review again. |
| `invalid` | Repair malformed metadata, missing rules, broken links or blocked obligations. |

Reasons accumulate. Invalid inputs on a rule take precedence over unknown history, then pending review. Failure to resolve the requested Git comparison remains an ordinary Git error (exit 3). The default returns a report. An explicit `--gate` exits 5 with `DRIFT_FAILED` and the report in error details only for unresolved **protected** rules. Run `check --strict` separately for general bundle health. The CLI never updates verification or review anchors.

### Private CI example

Use an authorized checkout with reviewed rules and policies from a protected revision and the candidate commit available as a local object. Pin the tool and adapter from that protected revision. Prevent a PR from weakening its own controls. Keep the output directory outside the checkout, restrict its readers and choose a fresh path.

```sh
python3 scripts/review_ci.py --base "$BASE_SHA" --head "$HEAD_SHA" \
  --out "$PRIVATE/review-$RUN_ID" >> "$GITHUB_STEP_SUMMARY"
```

The [adapter](../scripts/review_ci.py) prints a count-only summary and saves the drift report. It hands unresolved protected findings to `propose` with the same commit IDs, snapshot and evaluation time, then exits 5. A maintainer can add other findings using `--rule`. No PR is created.
