#!/usr/bin/env bash
# Manual only. Do not make this a dependency of normal CI.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
export PYTHONDONTWRITEBYTECODE=1
driver=validate
if [[ ${1:-} == tenant ]]; then
    driver=tenant
    shift
fi
if [[ ${1:-} == --help || ${1:-} == -h ]]; then
    exec python3 "benchmarks/on-demand/$driver.py" --help
fi
source scripts/lib-lucene-jars.sh
JARS="${VALIDATE_CACHE:-$HOME/.cache/lucene-validate}/jars"
mkdir -p "$JARS"
export VALIDATE_CP
VALIDATE_CP=$(lucene_classpath lucene-core lucene-analysis-common lucene-queries)
exec python3 "benchmarks/on-demand/$driver.py" "$@"
