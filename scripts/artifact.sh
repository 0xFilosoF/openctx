#!/bin/sh
# Install from the archive only. Prefetch locked dependencies before this step.
set -eu
export LC_ALL=C
repo=$(pwd)
version=$(cargo metadata --locked --no-deps --format-version 1 |
    jq -er '.packages[] | select(.name == "openctx") | .version')
package="openctx-$version"
archive="${1:-$repo/target/package/$package.crate}"
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

sed "s|^|$package/|" compat/package-files.txt > "$scratch/expected"
tar -tzf "$archive" > "$scratch/contents"
sort "$scratch/contents" > "$scratch/files"
diff -u "$scratch/expected" "$scratch/files"
tar -xzf "$archive" -C "$scratch"
src="$scratch/$package"
prefix="$scratch/prefix"
mkdir "$scratch/consumer"
cd "$scratch/consumer"
# Two archives can have the same version but different embedded Skills.
# Build from the extracted sources even when the caller uses a shared target.
CARGO_NET_OFFLINE=true cargo install --path "$src" --root "$prefix" \
    --target-dir "$scratch/target" --locked --offline
binary="$prefix/bin/openctx"
# The consumer has no upstream checkout, Git, Python, network or host settings.
run_cli() {
    env -i PATH="$prefix/bin" "$binary" "$@"
}
run_cli version --format json > version.json
commit=$(sed -n 's/^commit = "\(.*\)"/\1/p' "$repo/compat/okf.lock.toml")
jq -e --arg version "$version" --arg commit "$commit" \
    '.version == $version and .okf_commit == $commit' version.json > /dev/null
run_cli -C "$src/examples/delivery" check --strict
run_cli -C "$src/examples/delivery" pack --request request.v1.json > packet.json
cmp "$repo/tests/golden/delivery.json" packet.json
run_cli -C "$src/examples/glossary" check --strict
run_cli -C "$src/examples/glossary" pack --path src/outbound/send.py \
    --expect-policy outbound --format json --explain > glossary.json
jq -e '(.items | map(.id) | sort) == ["local:GLOSSARY","local:adr/identity","local:adr/retry"] and
    all(.items[]; .required and (.excerpt | not) and (.file | startswith(".openctx/knowledge/")))' \
    glossary.json > /dev/null
run_cli -C "$src/examples/delivery" search zzznomatch --retrieval fallback --format json > fallback.json
jq -e '.schema == "search.v2" and .outcome == "empty" and
    .retrieval == {"mode":"fallback","route":"lexical","degraded_reason":"feature_disabled"}' fallback.json > /dev/null
run_cli -C "$src/examples/delivery" pack --require local:rules/retry --retrieval fallback --format json > required.json
jq -e '.schema == "packet.v2" and .items[0].required and
    .retrieval == {"mode":"fallback","route":"lexical"}' required.json > /dev/null
run_cli skill print > printed.md
cmp "$src/skills/openctx-workflow/SKILL.md" printed.md
run_cli skill install --target claude
run_cli skill check --target claude
cmp printed.md .claude/skills/openctx-workflow/SKILL.md
cmp "$src/skills/openctx-author/SKILL.md" .claude/skills/openctx-author/SKILL.md
run_cli skill install --target agents
run_cli skill check --target agents
cmp printed.md .agents/skills/openctx-workflow/SKILL.md
cmp "$src/skills/openctx-author/SKILL.md" .agents/skills/openctx-author/SKILL.md

# Exercise first setup without a host profile, Git checkout or client executable.
# Removing one owner must keep shared Skills until the last removal.
mkdir "$scratch/first-run"
cd "$scratch/first-run"
run_cli add codex --dry-run --format json > preview.json
jq -e '.planned and (.changed | not)' preview.json > /dev/null
test ! -e .openctx
run_cli add codex --format json > connected.json
jq -e '.changed and .eligible_rules == 0 and .clients.codex.capabilities.mcp == "configured"' connected.json > /dev/null
run_cli add codex --format json | jq -e '.changed | not' > /dev/null
run_cli add pi --no-mcp --format json | jq -e '.clients.pi.capabilities.mcp == "disabled"' > /dev/null
run_cli remove codex --format json | jq -e '.preserved == []' > /dev/null
run_cli skill check --target agents
test ! -e .codex/config.toml
run_cli remove pi --format json | jq -e '.preserved == []' > /dev/null
test ! -e .openctx/clients.json
test ! -e .agents/skills/openctx-workflow/SKILL.md
test ! -e .agents/skills/openctx-author/SKILL.md
test -f .openctx/config.toml
test -d .openctx/knowledge
if [ -n "${GITHUB_OUTPUT:-}" ]; then
    printf 'version=%s\n' "$version" >> "$GITHUB_OUTPUT"
fi
echo "Offline archive installation and consumer smoke tests passed."
