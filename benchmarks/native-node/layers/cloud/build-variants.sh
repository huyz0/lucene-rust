#!/usr/bin/env bash
# Build in a disposable checkout after the original sessions. Run from /tmp/hot.
set -eo pipefail
test "$PWD" = /tmp/hot
test -f segments.json
test -f base32.so
layer=repo/benchmarks/native-node/layers/cloud
plugin=repo-sec/plugins/accelerated-search
test -f original.so
test -f original.jar
test ! -e experiment
cp -a baseline experiment
(cd experiment && git apply --include='opensearch-plugin/*' ../"$layer"/variants.patch)
find experiment/opensearch-plugin/src/main/java -name '*.java' >variant-sources
(
 cd repo
 patch=benchmarks/native-node/layers/cloud/variants.patch
 git apply --check --include='crates/*' "$patch"
 git apply --include='crates/*' "$patch"
 trap 'git apply -R --include="crates/*" "$patch"' EXIT
 cargo build --locked -j 3 --release -p lucene-ffi --no-default-features --features crypto,mimalloc
)
cp repo/target/release/liblucene_ffi.so planned.so
cp planned.so base32.so
cp planned.so "$plugin"/native/linux-x86_64/liblucene_ffi.so
export PATH="$PWD/jdk/bin:$PATH"
unset JAVA_TOOL_OPTIONS
javac -J-Xmx768m -proc:none -Xlint:all,-processing,-serial,-path -Werror \
    -cp "lib/*:modules/lang-painless/*:repo/target/opensearch-dist/3.9.0/compile-only/*:shared/*" -d repo-classes @variant-sources
jar cf "$plugin/lucene-rust-0.1.0.jar" -C repo-classes .
javac -proc:none -cp "runner:node34:repo-classes:lib/*:shared/*:modules/lang-painless/*" -d runner "$layer/FetchMatrix.java"
