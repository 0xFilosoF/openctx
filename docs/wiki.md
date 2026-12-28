# Editable human guides

Use a single publisher per locale and destination. Keep the [pull-only mirror](wikijs.md) on separate pages. An edit in the wiki can improve a guide immediately. A change to an agent rule goes through the [review workflow](review.md).

## Build a brief

New projects keep source rules in `.openctx/knowledge/` and select that root
in `.openctx/config.toml`. The fixture below reads its existing `knowledge/`
directory in place. Keep the wiki mapping and grants outside the bundle.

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

## Preserve edits

Keep one private [baseline](../schemas/v1/wiki-baseline.v1.json) after a successful publication and read-back. It binds the remote ID and revision to the actual Markdown, page identity, destination, input digest, ownership, authorized sources and section digests. The host supplies a [current observation](../schemas/v1/wiki-live.v1.json) from the site's Markdown editor. Use the actual immutable remote ID and the current revision, plus the SHA-256 of the UTF-8 source. A failed lookup or timeout is never proof of absence.

```sh
"$bin" wiki reconcile --permissions permissions.toml --base "$PRIVATE/base.json" \
  --current "$PRIVATE/live.json" --draft "$PRIVATE/draft.json" --format json
```

For first publication omit `--base`, provide an explicit unoccupied observation and add `--create`. For example, the synthetic observation is `{"schema":"wiki-live.v1","state":"absent","path":"operations/retry-delivery","locale":"en"}`. Use lowercase slash-separated paths with hyphens. Preserve the Markdown editor's standalone section comments. The CLI expects a single ordered start and end for each section.

The [update report](../schemas/v1/wiki-update.v1.json) includes the observed revision and one proposed operation. Inspect it even after exit zero.

| Operation | Publisher responsibility |
| --- | --- |
| `create` | Confirm the destination is free. Give the candidate to an authorized editor. |
| `patch` | Review the generated changes. The proposal preserves current editor sections and surrounding Markdown byte for byte. |
| `skip` | No write, including identical edits or an edit confined to team notes. |
| `review` | Resolve human edits to generated facts, competing edits, stale inputs, ambiguous markers, title or layout changes. Explicitly adopt, relocate or restore an unknown, moved or deleted page. |
| `restrict` | Alert the owner immediately to restrict or retire a live page with withdrawn access or unsupported facts. The report withholds the copy and conflict alternatives. |

### Publish only through a trusted host

The CLI never sends a write. The Wiki.js 3.10.0 [page update handler](https://github.com/requarks/wiki/blob/3.10.0/backend/api/pages.ts#L1536-L1622) accepts a partial update. A source change can leave earlier HTML in place. We found no atomic expected-revision check for this route. Keep Wiki.js and untested adapters in reviewed patch mode. A preflight read alone leaves a race. An automatic publisher for another target would need an atomic version precondition covering the same write, or create-if-absent for creation. On timeout, re-read before attempting anything else.

After the editor saves, read both the stored Markdown and the [rendered article](../schemas/v1/wiki-render.v1.json) at the same observed ID, revision, path and locale. Check the actual reader view, access and link destinations. The [example verifier](../scripts/wiki_readback.py) compares the full source, visible text and ordered links. It expects simple article HTML without the site's navigation. Treat unexpected transforms as review findings.

```sh
python3 scripts/wiki_readback.py --update "$PRIVATE/approved-update.json" \
  --live "$PRIVATE/stored.json" --render "$PRIVATE/render.json" \
  --out "$PRIVATE/verified-next.json"
```

Advance a private pointer only after successful read-back. Keep the previous good baseline and approved patch for rollback. Never restore withdrawn content without reauthorization. Do not copy wiki history, private sidecars or credentials into OKF.

### Optional isolated site job

The [integration script](../scripts/wiki_trial.mjs) needs a fresh disposable English-language site, the Markdown editor, a loopback-only network and a temporary account that can create a folder and edit its own test page. This job **writes and deliberately disrupts a synthetic page**. Never reuse a real instance. Supply the executable and playground paths via environment variables. Install Playwright Core outside the repository and expose it through `NODE_PATH`. Provision the account in the disposable site before running the job.

```sh
cargo build --locked
WIKI_PORT=3102 OPENCTX_BIN="$PWD/target/debug/openctx" \
  CHROMIUM="$BROWSER_BINARY" NODE_PATH="$TRIAL/node_modules" \
  node scripts/wiki_trial.mjs
```

Set `WIKI_TRIAL_EMAIL` and `WIKI_TRIAL_PASSWORD` in the isolated job. Destroy the site, database and profile afterwards. Ordinary CI uses only the offline verifier and synthetic Rust tests.

The [Wiki.js 3.10.0 release](https://github.com/requarks/wiki/releases/tag/3.10.0) ran on Linux with Node.js 26.15.1, PostgreSQL 17.5, Chromium 142.0.7444.134 and Playwright Core 1.66.1. In the Markdown UI the markers survived and stayed out of the reader copy. An editor added team notes, then approved evidence changed the example from `evt-42` to `evt-73`. Both changes survived in source and render. The locale and fragment link were checked and an identical rerun skipped the write. A refused save, stale HTML after a source-only save, simultaneous edits, a lost marker and revoked permission all prevented advancement. Other editors, versions and production deployments remain untested.
