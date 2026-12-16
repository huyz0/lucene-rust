#!/bin/bash
# Fetch micro-benchmark against a stock or patched OpenSearch core.
#   bench/run.sh build <index-dir> <docs> <bytes-per-doc>
#   bench/run.sh run <stock|patched> <index-dir> <variants> <hot|page|random> <hits> <rounds> [response]
# Env: OS_HOME (OpenSearch 3.9.0 tarball home), PATCHED_LIB (its lib/ with the patched server
# jar), NATIVE_LIB (liblucene_ffi.so), PLUGIN_CLASSES (opensearch-plugin/build/classes/java/main),
# CPU (core to pin, default 1).
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
JAVA=$OS_HOME/jdk/bin
OUT=${BENCH_CLASSES:-/tmp/fetchbench-classes}
lib() { [ "$1" = stock ] && echo "$OS_HOME/lib" || echo "$PATCHED_LIB"; }
compile() {
  mkdir -p "$OUT"
  "$JAVA/javac" -proc:none -d "$OUT" -cp "$PLUGIN_CLASSES:$(lib "$1")/*" "$HERE/FetchBench.java"
}
java_run() {
  local which=$1; shift
  env -u _JAVA_OPTIONS ${PERF:-} taskset -c "${CPU:-1}" "$JAVA/java" -Xms2g -Xmx2g ${JOPTS:-} --enable-native-access=ALL-UNNAMED \
    -Daccelerated.library.path="$NATIVE_LIB" -cp "$OUT:$PLUGIN_CLASSES:$(lib "$which")/*" \
    org.lucenerust.opensearch.FetchBench "$@"
}
case $1 in
  # bench/run.sh count <stock|patched> <index-dir> <variant> <shape> <hits> <requests> [response]: instructions:u for one variant
  count) compile "$2"; JOPTS="-Dhits=$6 -Dcount=$7 ${JOPTS:-}" PERF="${PERF-perf stat -x, -e instructions:u -o /dev/stderr}" \
           java_run "$2" run "$3" "$4" "$5" 1 1 "${8:-}" 2>&1 | grep -E "RESULT|instructions" ;;
  build) compile stock; java_run stock build "$2" "$3" "$4" ;;
  run) compile "$2"; JOPTS="-Dhits=$6 ${JOPTS:-}" java_run "$2" run "$3" "$4" "$5" "$7" 1 "${8:-}" | grep -E "RESULT|sink|Exception" | sed "s/^/$2 /" ;;
esac
