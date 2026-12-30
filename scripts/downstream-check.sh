#!/usr/bin/env bash
# Type-check an outside consumer against this checkout's crates
# (docs/public-api.md). Every lucene-rust git dependency the consumer's root
# manifest names is patched to the crate here, so the consumer builds against
# this tree instead of its pinned rev.
#
#   scripts/downstream-check.sh <consumer checkout> [cargo check args...]
#
# Default args: --workspace --all-targets --all-features.
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
consumer=$(cd "$1" && pwd)
shift
(( $# )) || set -- --workspace --all-targets --all-features
config=()
while read -r url; do
  for dir in "$here"/crates/*/; do
    name=$(basename "$dir")
    grep -q "^$name *= *{[^}]*git *= *\"$url\"" "$consumer/Cargo.toml" || continue
    config+=(--config "patch.\"$url\".$name.path=\"$dir\"")
  done
done < <(grep -oE 'git *= *"[^"]*lucene-rust[^"]*"' "$consumer/Cargo.toml" | sed -E 's/.*"(.*)"/\1/' | sort -u)
(( ${#config[@]} )) || { echo "downstream-check: no lucene-rust git dependency in $consumer/Cargo.toml" >&2; exit 1; }
echo "downstream-check: $(( ${#config[@]} / 2 )) crates patched to $here"
cd "$consumer"
# The consumer's lock file pins the old rev; let cargo move to the patched crates.
cargo check "${config[@]}" "$@"
