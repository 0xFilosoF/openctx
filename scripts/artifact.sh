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
CARGO_NET_OFFLINE=true cargo install --path "$src" --root "$prefix" --locked --offline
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
run_cli -C "$src/examples/delivery" search zzznomatch --retrieval fallback --format json > fallback.json
jq -e '.schema == "search.v2" and .outcome == "empty" and
    .retrieval == {"mode":"fallback","route":"lexical","degraded_reason":"feature_disabled"}' fallback.json > /dev/null
run_cli -C "$src/examples/delivery" pack --require local:rules/retry --retrieval fallback --format json > required.json
jq -e '.schema == "packet.v2" and .items[0].required and
    .retrieval == {"mode":"fallback","route":"lexical"}' required.json > /dev/null
run_cli skill print > printed.md
cmp "$src/skills/openctx-workflow/SKILL.md" printed.md
run_cli skill install --target agents
run_cli skill check --target agents
cmp printed.md .agents/skills/openctx-workflow/SKILL.md
if [ -n "${GITHUB_OUTPUT:-}" ]; then
    printf 'version=%s\n' "$version" >> "$GITHUB_OUTPUT"
fi
echo "Offline archive installation and consumer smoke tests passed."
