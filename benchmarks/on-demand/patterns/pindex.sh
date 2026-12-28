#!/bin/bash
# pindex.sh name segments deletes
N=$1; S=$2; D=$3; R=~/.cache/patterns/data/$N.tsv; O=~/.cache/patterns/idx/$N-s$S-d$D
[ -d $O/index ] && exit 0
mkdir -p $O; rows=$(wc -l < $R); flush=0; [ $S -gt 1 ] && flush=$(( (rows + S - 1) / S ))
env -u _JAVA_OPTIONS java -Xmx2g -cp /home/user/lucene-rust/benchmarks/on-demand/patterns/classes:$(cat /tmp/scripts/cp.txt) Patterns $O/index $R $flush $D > $O/stats.txt 2> $O/err.txt; grep Indexed $O/err.txt
