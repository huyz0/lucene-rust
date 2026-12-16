#!/bin/bash
# bench/run.sh build <dir> <docs> <bytes> | ab <dir> <variants> <shape> <hits> <rounds> [response] | count <dir> <variant> <shape> <hits> <requests> [response]
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
JAVA=$OS_HOME/jdk/bin
OUT=${BENCH_CLASSES:-/tmp/fetchbench-classes}
mkdir -p "$OUT"
"$JAVA/javac" -proc:none -d "$OUT" -cp "$PLUGIN_CLASSES:$OS_HOME/lib/*" "$HERE/FetchBench.java"
j() { env -u _JAVA_OPTIONS taskset -c "${CPU:-1}" "$JAVA/java" -Xms2g -Xmx2g ${JOPTS:-} --enable-native-access=ALL-UNNAMED \
    -Daccelerated.library.path="$NATIVE_LIB" -cp "$OUT:$PLUGIN_CLASSES:$OS_HOME/lib/*" org.lucenerust.opensearch.FetchBench "$@"; }
case $1 in
  build) j build "$2" "$3" "$4" ;;
  ab) JOPTS="-Dhits=$5" j run "$2" "$3" "$4" "$6" 1 "${7:-}" | grep RESULT ;;
  count) JOPTS="-Dhits=$5 -Dcount=$6" j run "$2" "$3" "$4" 1 1 "${7:-}" | grep COUNT ;;
esac
