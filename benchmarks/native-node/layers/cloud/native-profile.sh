#!/usr/bin/env bash
# Run from /tmp/hot after build-variants.sh. Only the probe library is instrumented.
set -eo pipefail
test "$PWD" = /tmp/hot
test -f planned.so
(
 cd repo
 patch=benchmarks/native-node/layers/cloud/variants.patch
 test ! -e .disposable-profile
 touch .disposable-profile
 save=$(mktemp -d)
 git apply --include="crates/*" "$patch"
 files=(crates/lucene-codecs/src/{stored_fields,compression}.rs crates/lucene-ffi/src/jvm_fetch.rs)
 cp --parents "${files[@]}" "$save/"
 restore_probe_sources() {
    for f in "${files[@]}"; do cp "$save/$f" "$f"; done
    git apply -R --include="crates/*" "$patch"
    unlink .disposable-profile
 }
 trap restore_probe_sources EXIT
 python3 benchmarks/native-node/layers/cloud/probe.py
 cargo build --release --locked -j 3 -p lucene-ffi --no-default-features --features crypto,mimalloc
 cp target/release/liblucene_ffi.so /tmp/hot/probe.so
)
source repo/benchmarks/native-node/layers/cloud/environment.sh
for variant in base block; do
  opt=""
  if [[ "$variant" == block ]]; then opt=-Dfetch.block=true; fi
  printf 'page 1 3000\n' | taskset -c 0-2 java $opt -Daccelerated.library.path=$PWD/probe.so --add-modules=jdk.incubator.vector -Xms1g -Xmx1g --enable-native-access=ALL-UNNAMED -XX:ActiveProcessorCount=6 -cp 'runner:node34:repo-classes:lib/*:shared/*:modules/lang-painless/*' org.lucenerust.opensearch.LocalLayer ffm "$(cat index-path)" >"native-$variant.log" 2>&1
done
