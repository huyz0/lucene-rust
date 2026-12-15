#!/bin/bash
set -eo pipefail
test "$PWD" = /tmp/hot
export JAVA_HOME="$PWD/jdk"
export PATH="$JAVA_HOME/bin:$PATH"
export CARGO_BUILD_JOBS=4
unset JAVA_TOOL_OPTIONS
for d in repo head; do
mkdir -p $d-classes; find $d/opensearch-plugin/src/main/java -name '*.java' > $d-sources
javac -J-Xmx768m -J-XX:ActiveProcessorCount=2 -proc:none -Xlint:all,-processing,-serial,-path -Werror -cp "lib/*:modules/lang-painless/*:plugins/opensearch-security/opensearch-rest-client-3.9.0.jar:shared/*" -d $d-classes @$d-sources >$d-java.log 2>&1 || { head -14 $d-java.log; exit 1; }
done
bash homes.sh
cd repo
cargo build --locked --release -p lucene-ffi --no-default-features --features crypto,mimalloc
cp target/release/liblucene_ffi.so ../base32.so
python3 ../probe.py
