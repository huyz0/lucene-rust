#!/usr/bin/env bash
# Opt this checkout in without changing the user-wide Cargo configuration.
set -euo pipefail
cd "$(dirname "$0")/.."
sccache --version
if [[ ! -e .cargo/sccache.toml ]]; then
  set -C
  cat > .cargo/sccache.toml <<'TOML'
[build]
rustc-wrapper = "sccache"
incremental = false

[env]
SCCACHE_CACHE_SIZE = "10G"
TOML
fi
