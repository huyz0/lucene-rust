#!/bin/bash
# Stock OpenSearch against plugin builds on the Confluence-style corpus (gen.py first), one shard, force merged.
# Loads each node once (indexing time, CPU and store size), then alternates stock and each build for ROUNDS_AB
# rounds of os_bench.py time. Node on NODE_CPUS (0-2), driver on DRIVER_CPU (3).
#   CORPUS=/data/conf BUILDS="main=/p/liblucene_ffi.so[,new=/p/new.so]" [ROUNDS_AB=2] [OUT=out/os] os-ab.sh
set -e
HERE=$(cd "$(dirname "$0")" && pwd)
source "$HERE/../native-node/native-node.sh"
: "${BUILDS:?label=lib.so,...}"; : "${CORPUS:?corpus dir from gen.py}"
ROUNDS_AB=${ROUNDS_AB:-2}; D=${DATA_DIR:-$NODE_HOME/confdata}; OUT=${OUT:-$HERE/out/os}
mkdir -p "$OUT"
DRV="taskset -c ${DRIVER_CPU:-3} python3 -I $HERE/os_bench.py"
IFS=, read -ra B <<< "$BUILDS"; first=${B[0]#*=}
trap native_stop EXIT
$DRV bulk "$CORPUS"
if [ -z "${SKIP_LOAD:-}" ]; then
  rm -rf "$D"
  native_start stock "$D/stock"; $DRV load $U "$CORPUS" | tee "$OUT/load-stock.json"
  native_start plugin "$D/plugin" "$first"; $DRV load $U "$CORPUS" accelerated | tee "$OUT/load-${B[0]%%=*}.json"
fi
for r in $(seq "$ROUNDS_AB"); do
  native_start stock "$D/stock"; $DRV time $U "$CORPUS" stock "$OUT/time-stock-r$r.json"
  for b in "${B[@]}"; do native_start plugin "$D/plugin" "${b#*=}"; $DRV time $U "$CORPUS" "${b%%=*}" "$OUT/time-${b%%=*}-r$r.json"; done
done
native_stop
python3 -I "$HERE/os_bench.py" report "$OUT" | tee "$OUT/report.txt"
