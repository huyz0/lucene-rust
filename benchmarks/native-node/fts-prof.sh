#!/bin/bash
# fts-prof.sh KIND [LIB.so]: per shape in PROF_SHAPES (a|b), a closed loop of CLIENTS keep-alive connections (wiki_bench conc) with
# async-profiler (cpu event, per thread) over the middle of it; collapsed stacks to out/prof/KIND-<n>.collapsed, qps and node CPU/request to out/prof/KIND-loop.jsonl.
#   BENCH_EXT=fts_shapes OUT_DIR=/data/fts DATA_DIR=/data/ftsnodes PROF_SHAPES="term frequent|wildcard leading (*suffix)" ./fts-prof.sh plugin /p/main.so
set -e
cd "$(dirname "$0")"; source ./native-node.sh
KIND=$1; LIB=${2:-}; : "${OUT_DIR:?}"; D=${DATA_DIR:?}; O=out/prof; mkdir -p $O /tmp/prof; chmod 777 /tmp/prof
SECS=${SECS:-26}; WARM=${WARM:-10}; AP=${AP:-/root/ap-dl/async-profiler-4.2-linux-x64/bin/asprof}; CLIENTS=${CLIENTS:-8}; TAG=${PTAG:-$KIND}
trap native_stop EXIT
native_start $KIND "$D/$KIND" $LIB
PID=$(pgrep -f "org.opensearch.bootstrap.OpenSearch" | head -1)
: > $O/$TAG-loop.jsonl; i=0
IFS='|' read -ra SH <<< "${PROF_SHAPES:?shapes separated by |}"
for S in "${SH[@]}"; do
  i=$((i+1))
  taskset -c 3 python3 -I wiki_bench.py conc $U "$OUT_DIR" "$S" $SECS $PID 1 $CLIENTS $WARM >> $O/$TAG-loop.jsonl &
  LP=$!
  sleep $((WARM+3))
  $AP -e cpu -t -i 1ms -d 10 -o collapsed -f /tmp/prof/p.txt $PID >/dev/null; cp /tmp/prof/p.txt $O/$TAG-$i.collapsed
  echo "$S" > $O/$TAG-$i.name; wait $LP
done
echo prof-done $KIND
