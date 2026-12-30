#!/bin/bash
# One command for the Confluence-style full-text + vector bench (README.md).
#   benchmarks/confluence/bench.sh engine        Java Lucene 10.6.1 vs our engine on one Java-written index
#   BUILDS="main=/p/liblucene_ffi.so" benchmarks/confluence/bench.sh opensearch   stock OpenSearch vs the plugin
#   benchmarks/confluence/bench.sh all
# Environment: FILES (source parquet files, 1-6, default 4: ~90k docs), DATA (cache dir, default
# ~/.cache/confluence-bench), LAYOUTS ("1" = one segment; "8:10" adds 8 segments + 10% deletes), ROUNDS, REPS,
# SHAPES (substrings), and os-ab.sh's ROUNDS_AB, NODE_CPUS, DRIVER_CPU, HEAP.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd); REPO=$(cd "$HERE/../.." && pwd)
WHAT=${1:-engine}; FILES=${FILES:-4}; DATA=${DATA:-$HOME/.cache/confluence-bench}; LAYOUTS=${LAYOUTS:-1}
CORPUS=$DATA/c$FILES; OUT=${OUT:-$HERE/out}
mkdir -p "$DATA" "$OUT"
[ -f "$CORPUS/meta.json" ] || (cd /tmp && CONF_CACHE=$DATA/src python3 -I "$HERE/gen.py" "$CORPUS" --files "$FILES")

if [ "$WHAT" = engine ] || [ "$WHAT" = all ]; then
  JARS=$DATA/jars; CLS=$DATA/java
  [ -f "$JARS/lucene-core-10.6.1.jar" ] || (cd "$REPO/deps" && ./gradlew -q fetch \
    -Pcoordinates=org.apache.lucene:lucene-core:10.6.1,org.apache.lucene:lucene-analysis-common:10.6.1 -PoutDir="$JARS")
  CP=$(ls "$JARS"/*.jar | tr '\n' ':')
  mkdir -p "$CLS"; env -u _JAVA_OPTIONS -u JAVA_TOOL_OPTIONS javac -nowarn -cp "$CP" -d "$CLS" "$HERE/Confluence.java" 2>&1 | grep -v '^Note:' || true
  export CONF_CP="$CLS:$CP"
  cargo build -q --release --manifest-path "$HERE/rust/Cargo.toml"
  for L in $LAYOUTS; do
    SEG=${L%%:*}; DEL=0; [ "$L" != "$SEG" ] && DEL=${L#*:}
    IDX=$DATA/idx/c$FILES-s$SEG-d$DEL
    ls "$IDX"/segments_* >/dev/null 2>&1 || \
      env -u _JAVA_OPTIONS -u JAVA_TOOL_OPTIONS java -Xmx6g --add-modules jdk.incubator.vector -cp "$CONF_CP" Confluence index "$IDX" "$CORPUS" "$SEG" "$DEL" 2>&1 | grep -v WARN
    python3 -I "$HERE/run.py" engine "$CORPUS" "$IDX" "$OUT/engine-c$FILES-s$SEG-d$DEL.json" --rounds "${ROUNDS:-3}" --reps "${REPS:-5}" \
      ${SHAPES:+--shapes "$SHAPES"} | tee "$OUT/engine-c$FILES-s$SEG-d$DEL.txt"
  done
fi

if [ "$WHAT" = opensearch ] || [ "$WHAT" = all ]; then
  : "${BUILDS:?BUILDS=label=/path/liblucene_ffi.so (cargo build --profile dist -p lucene-ffi --features mimalloc; native_setup once, see ../native-node/README.md)}"
  CORPUS=$CORPUS OUT=$OUT/os-c$FILES "$HERE/os-ab.sh"
fi
