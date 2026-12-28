#!/bin/bash
# rprof.sh bin idx "clauses" mode limit reps lines
B=$1; I=$2; Q=$3; M=$4; L=$5; N=${6:-10}; K=${7:-200}
[ "$L" = exact ] && L=18446744073709551615
for i in $(seq $K); do echo "$N 10 $L $Q | $M"; done > /tmp/rq.txt
P=/usr/lib/linux-tools/6.8.0-31-generic/perf
taskset -c 0 $P record -q -F 2000 -o /tmp/pp.data $B ~/.cache/patterns/idx/$I/index < /tmp/rq.txt > /tmp/rout.txt 2>/dev/null
python3 -c "
v=[int(x) for l in open('/tmp/rout.txt') if '\t' in l for x in l.split('\t')[1].split()]; v=v[len(v)//2:]; v.sort(); print('p50 us', v[len(v)//2]/1e3, open('/tmp/rout.txt').readline()[:40])"
$P report -i /tmp/pp.data --no-children --stdio --percent-limit 2 2>/dev/null | grep -E "^ +[0-9]" | sed -E 's/(_R[A-Za-z0-9_]{0,120})[A-Za-z0-9_.]*/\1/' | cut -c1-190 | head -${TOPN:-16}
