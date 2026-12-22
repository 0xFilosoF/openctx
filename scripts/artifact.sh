#!/bin/sh
# Install from the archive only. Prefetch locked dependencies before this step.
set -eu
export LC_ALL=C
repo=$(pwd)
package="openctx-0.1.0"
archive="${1:-$repo/target/package/$package.crate}"
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

tar -tzf "$archive" > "$scratch/contents"
sed "s|^$package/||" "$scratch/contents" | sort > "$scratch/files"
diff -u compat/package-files.txt "$scratch/files"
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
grep -q -F "$(sed -n 's/^commit = "\(.*\)"/\1/p' "$src/compat/okf.lock.toml")" version.json
run_cli -C "$src/examples/delivery" check --strict
run_cli -C "$src/examples/delivery" pack --request request.v1.json > packet.json
cmp "$repo/tests/golden/delivery.json" packet.json
run_cli skill print > printed.md
cmp "$src/skills/openctx-workflow/SKILL.md" printed.md
run_cli skill install --target agents
run_cli skill check --target agents
cmp printed.md .agents/skills/openctx-workflow/SKILL.md
echo "Offline archive installation and consumer smoke tests passed."
