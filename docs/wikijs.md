# Publish a pull-only mirror to Wiki.js

For pages that people edit, use [the documentation brief and review workflow](wiki.md). Give those destinations a separate publisher.

Wiki.js can show approved rules to people who do not work in Git. Keep the Git bundle as the only source and publish generated copies in one direction. openctx does not connect to Wiki.js.

## Why not sync the bundle itself

When Wiki.js writes a page back to Git, it [builds the YAML from its own fields](https://github.com/requarks/wiki/blob/3.10.0/backend/helpers/storageFiles.ts#L345-L359). `type`, `verified` and every `x-openctx-*` key are lost. Without `type` a file is no longer a rule for openctx.

Read the source Markdown files when you build the copies. `openctx get` and `openctx pack` print a report for an agent, also with `--format md`.

## Set up the knowledge repository

1. Keep the originals on `main` under `.openctx/knowledge/` or the bundle root configured in `.openctx/config.toml`. Run `openctx check --strict` from the project root on every change and stop publication when it fails.
2. After a merge into `main`, let a CI script build a clean `dist/wikijs/` directory. Include only the sections that the wiki readers may see and only `stable` rules, which is the default status. Skip `draft` and `deprecated` rules, `index.md` and `log.md`.
3. Copy the title, description, tags and text of each rule. Add `editor: markdown`, because Wiki.js imports only files that declare an editor, and `published: true`. Point internal links to the wiki pages. With locale prefixes enabled, `dist/wikijs/en/rules/retry.md` looks like this.

   ```markdown
   ---
   title: Retry
   editor: markdown
   published: true
   ---

   Reuse the original event ID on every attempt.
   ```

4. Mirror the directory to the root of a separate `wiki` branch, including deletions.
5. In the Wiki.js [Git storage](https://github.com/requarks/wiki/blob/3.10.0/backend/modules/storage/git/definition.yml), select the `wiki` branch and the `Pull only` direction. Use a dedicated site and close direct editing of the published pages.
6. The first sync does not import files that already exist in the branch. Run `Import Everything` once after it. The repository replaces colliding pages, which is another reason for a dedicated site.

To change a published rule, open a pull request for its source under `.openctx/knowledge/`. Substitute your configured root if you adopted an existing bundle.

## Verify

- `git diff --exit-code HEAD -- .openctx/knowledge/` succeeds after the build.
- The wiki shows the text with working links and without YAML or openctx report blocks.
- After a rule becomes a `draft`, the next publication and sync remove its page. The original stays on `main`.

These steps were checked against the Wiki.js 3.10.0 source and not on a running site.
