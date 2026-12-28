#!/bin/bash
# mp50.sh idx clauses mode runs bin...  -> p50 per run, per binary, interleaved
I=$1; Q=$2; L=$3; R=$4; shift 4
[ "$L" = exact ] && L=18446744073709551615
for i in $(seq 150); do echo "10 10 $L $Q | ${MODE:-score}"; done > /tmp/mq.txt
for r in $(seq $R); do for B in "$@"; do
 taskset -c 1 $B ~/.cache/patterns/idx/$I/index < /tmp/mq.txt 2>/dev/null | python3 -c "
import sys
v=[int(x) for l in sys.stdin if '\t' in l for x in l.split('\t')[1].split()]; v=v[len(v)//2:]; v.sort(); print('$(basename $B)', round(v[len(v)//2]/1e3))"
done; done | sort | awk '{a[$1]=a[$1]" "$2} END{for(k in a) print k, a[k]}'
