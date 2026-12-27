# Editable human guides

Use a single publisher per locale and destination. Keep the [pull-only mirror](wikijs.md) on separate pages. An edit in the wiki can improve a guide immediately. A change to an agent rule goes through the [review workflow](review.md).

## Build a brief

Start with the [synthetic mapping](../fixtures/wiki/docs/wiki.toml), [publisher grants](../fixtures/wiki/permissions.toml) and two reviewed OKF rules. The example grants are public test data. In CI supply approved grants from the host, independent of changes to the editorial mapping.

```sh
cargo build --locked
bin="$PWD/target/debug/openctx"
cd fixtures/wiki
"$bin" check --strict --as-of 2026-12-01T00:00:00Z
"$bin" wiki plan --spec docs/wiki.toml --permissions permissions.toml \
  --page delivery-retries --locale en --format json
```

The [plan](../schemas/v1/wiki-plan.v1.json) orders pages by ID and locale. Section order comes from the mapping. A documentation owner can change audience, question, examples, layout and instructions without editing the rules. Page identity is the ID and locale. Each locale has its own grants. A route collision blocks both pages even when asking for just one.

Store the spec outside OKF. Use one `[[grants]]` entry for each permitted audience, locale and source ID. Pin the full source file SHA-256, one inclusive body line range and optional `facts`. A fact maps a required fact label to the owner's canonical value. Two approved sources giving different values for a fact block the page. Unstructured contradictions still need review. The host can obtain hashes and ranges from a complete packet. A changed hash requires new approval. Omitting `--permissions` grants nothing.

A section can cite only its listed sources. Also list and authorize replacements and prerequisites. An ordinary link grants no access. Each final source must be stable, current and at or above the stricter of the workspace and page trust floors. A required failure, restricted prerequisite or conflicting fact blocks the page and removes its excerpts. Check `blockers` on each page. Optional omissions appear in `omitted`. Neither the full report nor the permissions file belongs in the wiki. Give a writer just the selected authorized page and the snapshot and digest fields it needs.

## Draft and check

```sh
"$bin" wiki draft --page delivery-retries --locale en --permissions permissions.toml \
  --format json > "$PRIVATE/draft.json"
"$bin" wiki validate --draft "$PRIVATE/draft.json" --permissions permissions.toml --format json
```

The deterministic writer quotes the approved lines. A writer can instead paraphrase or translate them in [wiki-draft.v1](../schemas/v1/wiki-draft.v1.json). Answer the reader's question in the opening paragraph. Use short headings, define unusual terms, give one concrete example and explain only sourced exceptions. Link to deeper material. Keep YAML, retrieval metrics, packet JSON and internal IDs out of the copy.

> **Keep the original event ID on every retry.** If the first attempt used `evt-42`, use `evt-42` again on the second attempt.

The `claims` list cites each section's Markdown lines separately from the copy. Both ranges start at one and include their endpoints. Cover every nonblank line, cite only an approved range in that section and cover each required fact with its full supporting range. Leave editor-owned sections out of the draft. The [validation result](../schemas/v1/wiki-validation.v1.json) confirms structure and citations. Ask a reviewer to check meaning, audience, exclusions, links and translations before publication. Keep the approved draft digest with the decision.

## CI order

After an approved knowledge change, run the strict check, rebuild the brief, stop blocked pages and send one audience's allowed material to its writer. Validate again with the current configuration, grants and time. A stale digest or snapshot invalidates the draft. The page digest covers the workspace snapshot, raw mapping and permissions digests, approved excerpts and eligibility results. The evaluation instant is recorded separately. Skip authoring when the page digest matches and fresh eligibility checks still pass. Recheck on expiry even when Git has no changes. The CLI has no network connection to the publisher.
