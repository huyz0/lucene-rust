#!/usr/bin/env bash
set -euo pipefail
export PATH="$PWD/jdk/bin:$PATH"
cp28='checks28:overlay28:classes28:lib/*:modules/lang-painless/*:plugins/opensearch-security/opensearch-rest-client-3.9.0.jar:plugins/accelerated-search/*'
for kind in base sink; do
    LD_PRELOAD=libtinfo.so.6 perf record -e cpu-clock:u -F 399 --call-graph dwarf,4096 -o "$kind.data" \
      java -Xms384m -Xmx384m -XX:ActiveProcessorCount=4 -XX:+PreserveFramePointer \
      --enable-native-access=ALL-UNNAMED -ea -Dbench.focus=true -Daccelerated.library.path="$PWD/$kind"28.so \
      -cp "$cp28" org.lucenerust.opensearch.StageBench stage-data > "$kind.focus"
    # Only export sampled symbols inside the experiment's own native library.
    LD_PRELOAD=libtinfo.so.6 perf report --stdio --no-children -i "$kind.data" \
      --sort dso,symbol --dsos "$kind"28.so -g none --percent-limit 0.1 >"results/$kind.perf.txt"
done
