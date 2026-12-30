#!/usr/bin/env bash
# Resolve paths on the host, before Docker preflight or the machine-wide lock.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
runner=$1
shift
case "$runner" in
  docker|native|hook) ;;
  *) echo "usage: bash scripts/change-gate.sh docker|native|hook [--plan|--staged|--base REV]" >&2; exit 2 ;;
esac
python=python3
if ! "$python" -c 'import sys; assert sys.version_info.major == 3' 2>/dev/null; then python=python; fi
preview=false
if [[ ${1:-} == --plan ]]; then preview=true; shift; fi
case "${1:-}" in
  ""|--staged|--base) ;;
  *) echo "gate: unexpected option $1" >&2; exit 2 ;;
esac
plan=$("$python" scripts/change-gate.py "$@")
[[ -n $plan ]] || exit 1
echo "gate: $plan"
if $preview; then exit 0; fi
if [[ " $plan " == *" full "* && ${SMART_GATE_NO_FULL:-0} == 1 ]]; then
  echo "gate: full gate required, refused by --no-full" >&2
  exit 2
fi

run() {
  if [[ $runner == hook ]]; then
    if command -v docker >/dev/null && docker info >/dev/null 2>&1; then
      runner=docker
    else
      runner=native
    fi
  fi
  if [[ $runner == docker ]]; then
    bash scripts/docker-test.sh "$@"
  elif [[ $1 == gate ]]; then
    bash scripts/gate.sh
  else
    "$@"
  fi
}

read -ra checks <<< "$plan"
packages=()
for check in "${checks[@]}"; do
  case "$check" in
    tooling)
      for script in scripts/{gate,change-gate,bench-compare}.sh; do bash -n "$script"; done
      test -x scripts/gate && test -x scripts/bench-compare.sh || exit 1
      "$python" scripts/gate --help >/dev/null
      "$python" scripts/test-change-gate.py
      "$python" scripts/test-smart-gate.py
      "$python" scripts/test-bench-gate.py ;;
    skills) "$python" scripts/change-gate.py --skills ;;
    docs)
      "$python" scripts/change-gate.py --docs "$@"
      "$python" scripts/check-parity.py
      "$python" scripts/check-settings-docs.py ;;
    inventory:*) run python3 scripts/check-port-inventory.py --module "${check#inventory:}" --require-jar ;;
    crate:*) packages+=(-p "${check#crate:}") ;;
    full) run gate --full ;;
    *) echo "gate: invalid selection" >&2; exit 1 ;;
  esac
done
if (( ${#packages[@]} )); then
  # A crate that outside consumers call also runs their contract
  # (docs/public-api.md), so a removed or moved API fails on the PR.
  for p in "${packages[@]}"; do
    if [[ $p != -p ]] && grep -qs "^$p = " crates/lucene-api-contract/Cargo.toml; then
      packages+=(-p lucene-api-contract)
      break
    fi
  done
  run cargo test --locked "${packages[@]}" --tests
fi
