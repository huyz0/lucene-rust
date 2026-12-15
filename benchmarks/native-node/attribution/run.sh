#!/bin/bash
# Run from /tmp/hot in the disposable sandbox.
set -eo pipefail
test "$PWD" = /tmp/hot
export PATH=$PWD/jdk/bin:$PATH
export PYTHONPATH=$PWD/repo/benchmarks/native-node:$PWD/repo/opensearch-plugin/e2e
unset JAVA_TOOL_OPTIONS JAVA_OPTS
source env32.sh
run() {
  local name="$2-$1-$3"
  python3 -u bench.py "$@" >"$name.log" 2>&1 || {
    tail -13 "$name.log"
    exit 1
  }
  echo "$name passed"
}
if [[ $# != 0 ]]; then run "$@"; exit; fi
for pass in timing profile; do
  for v in stock standard direct; do run "$v" local "$pass"; done
  for v in stock standard enhanced; do run "$v" sec "$pass"; done
done
