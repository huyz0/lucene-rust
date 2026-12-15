#!/usr/bin/env bash
# sbx only. See policy.md for the disposable staging layout.
set -euo pipefail
[[ "$PWD" == /tmp/hot ]]
export PATH="$PWD/jdk/bin:$PATH"
export PYTHONPATH="$PWD/repo/benchmarks/native-node:$PWD/repo/opensearch-plugin/e2e"
unset JAVA_TOOL_OPTIONS JAVA_OPTS
mkdir -p results
source env28.sh
bench=repo/benchmarks/native-node
node() {
  local kind=$1 phase=$2 tag=$3 dist=secure28
  if [[ $phase = alloc ]]; then dist=allocsecure28; kind+=alloc; fi
  cp "${kind}30.so" "$dist/plugins/accelerated-search/native/linux-x86_64/liblucene_ffi.so"
  TRIAL="$tag" python3 -u "$bench/policy_pressure.py" "$dist" data-policy "$phase" --engine --security >"$tag-$phase.log" 2>&1 || { tail -16 "$tag-$phase.log"; tail -3 data-policy/0/stdout; return 1; }
  if [[ $phase != setup ]]; then cp "$tag-$phase.jsonl" results/; fi
  if [[ $tag = *profile* ]]; then
     for key in read dls fls mask all; do
       java -Xmx512m -cp checks30 ReadProfile "$tag-$key"-{0,1,2}.jfr >"results/$tag-$key.csv" 2>"results/$tag-$key.folded"
     done
  fi
  echo "$tag-$phase OK"
}
"$@"
