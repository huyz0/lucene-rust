#!/bin/bash
# pprof.sh <idx> <pattern> <limit> [reps] [lines]
I=$1; K=$2; L=$3; N=${4:-20}; M=${5:-200}; D=~/.cache/patterns/idx/$I/index
RL=$(python3 /tmp/scripts/pline.py $I $K $L rust); JL=$(python3 /tmp/scripts/pline.py $I $K $L java)
echo "Q: $RL"
for i in $(seq $M); do echo "${RL/\{n\}/$N}"; done > /tmp/rq.txt
for i in $(seq $M); do echo "${JL/\{n\}/$N}"; done > /tmp/jq2.txt
P=/usr/lib/linux-tools/6.8.0-31-generic/perf
taskset -c 0 $P record -q -F 2000 -o /tmp/pp.data /home/user/lucene-rust/benchmarks/on-demand/patterns/target/release/patterns $D < /tmp/rq.txt > /tmp/rout.txt 2>/dev/null
AP=$(ls -d /tmp/ap/*/)
env -u _JAVA_OPTIONS taskset -c 0 java -Xms256m -Xmx2g --add-modules jdk.incubator.vector -agentpath:${AP}lib/libasyncProfiler.so=start,event=cpu,interval=200us,file=/tmp/jp.txt,flat=40,traces=0,include='*Patterns*' -cp /home/user/lucene-rust/benchmarks/on-demand/patterns/classes:$(cat /tmp/scripts/cp.txt) Patterns $D < /tmp/jq2.txt > /tmp/jout2.txt 2>/dev/null
python3 - <<'PY'
def s(f):
    v=[int(x) for l in open(f) if '\t' in l for x in l.split('\t')[1].split()]; v=v[len(v)//2:]; v.sort(); n=len(v); return v[n//2]/1e3
print("rust p50 %.1f us   java p50 %.1f us" % (s('/tmp/rout.txt'), s('/tmp/jout2.txt')))
PY
echo "--- rust"; $P report -i /tmp/pp.data --no-children --stdio --percent-limit 1.5 2>/dev/null | grep -E "^ +[0-9]" | sed -E 's/(_R[A-Za-z0-9_]{0,110})[A-Za-z0-9_.]*/\1/' | head -22
echo "--- java"; grep -A40 "ns  percent" /tmp/jp.txt | grep -vE "Phase|Node::|Arena|Connection|IndexSet|_\[k\]|Compile|Matcher::|Type::|PhaseIdeal|C2|JVM|Parse|Interpreter|^ *-" | head -22
