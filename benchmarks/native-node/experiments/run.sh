#!/usr/bin/env bash
# sbx only. Run from the staging directory built by README.md.
set -euo pipefail
[[ "$PWD" == /tmp/hot ]]
export PATH="$PWD/jdk/bin:$PATH"
export PYTHONPATH="$PWD/repo/benchmarks/native-node:$PWD/repo/opensearch-plugin/e2e"
unset JAVA_TOOL_OPTIONS JAVA_OPTS
mkdir -p results
source env28.sh
cp28='checks28:overlay28:classes28:lib/*:modules/lang-painless/*:plugins/opensearch-security/opensearch-rest-client-3.9.0.jar:plugins/accelerated-search/*'
stage() {
    local kind=$1 trial=$2 borrow=$3 alloc=$4
    local lib=$kind
    if [[ "$alloc" == true ]]; then lib+="alloc"; fi
    java -Xmx384m -Xms384m -XX:ActiveProcessorCount=4 --enable-native-access=ALL-UNNAMED -ea \
      -Daccelerated.library.path="$PWD/$lib"28.so -Dbench.borrow="$borrow" -Dbench.alloc="$alloc" \
      -cp "$cp28" org.lucenerust.opensearch.StageBench stage-data \
      > "results/stage-$kind-$borrow-$alloc-$trial.csv"
}
micro() {
    for trial in 1 2 3; do
        if [[ "$trial" = 2 ]]; then order="sink base"; else order="base sink"; fi
        for kind in $order; do
          for borrow in false true; do
            stage "$kind" "$trial" "$borrow" false
          done
        done
    done
    for kind in base sink; do
      for borrow in false true; do stage "$kind" 1 "$borrow" true; done
    done
}
node() {
    local config=$1 variant=$2 phase=$3 dist=dist28
    local -a opts=()
    if [[ $config = tls ]]; then dist=secure28; opts=(--engine --security); fi
    local lib=base
    if [[ $variant = *sink* ]]; then lib=sink; fi
    if [[ $phase = alloc ]]; then dist="alloc$dist"; lib+="alloc"; fi
    cp "$lib"28.so "$dist/plugins/accelerated-search/native/linux-x86_64/liblucene_ffi.so"
    local name=$config-$variant
    local log="$name-$phase.log"
    TRIAL="$name" python3 -u node_variants.py "$dist" "data-$config" "$phase" "${opts[@]}" >"$log" 2>&1 || {
        tail -14 "$log"; tail -5 data-"$config"/0/stdout; return 1; }
    if [[ $phase != setup ]]; then cp "$name-$phase.jsonl" results/; fi
    if [[ $variant == *profile* ]]; then
        java -Xmx512m -cp checks28 ReadProfile "$name"-{0,1,2}.jfr >"results/$name.csv" 2>"results/$name.folded"
    fi
    echo "$name-$phase OK"
}
prepare() {
    local dist=$1
    python3 repo/benchmarks/native-node/prepare_pressure_probe.py "$dist" "alloc$dist" \
      repo/opensearch-plugin/src/main/java/org/lucenerust/opensearch/RestStatsAction.java basealloc28.so
}
"$@"
