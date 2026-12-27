# Review implementation evidence

## Propose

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
