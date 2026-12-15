#!/usr/bin/env bash
# From a fresh /tmp/hot with repo pointing at the checkout, after opensearch-dist.sh.
set -eo pipefail
test "$PWD" = /tmp/hot
test ! -e stock-sec
umask 077
layer=repo/benchmarks/native-node/layers
dist=${NODE_HOME:-$HOME/os-native}/stock
cp "$layer"/*.{py,sh,java,rs} "$layer"/cloud/*.py .
cp -al "$dist"/{agent,bin,modules,lib,jdk} .
cp -a "$dist/config" .
mkdir -p plugins/accelerated-search/native/linux-x86_64
cp -al "$dist"/plugins/{opensearch-custom-codecs,opensearch-security} plugins/
cp -a repo/target/opensearch-dist/3.9.0/shared .
export PATH="$PWD/jdk/bin:$PATH"
unset JAVA_TOOL_OPTIONS
mkdir baseline
git -C repo archive 9c5167d795de5c7304b3a9aafb9cafe619b1a8f6 opensearch-plugin/src/main opensearch-plugin/src/plugin-metadata | tar -x -C baseline
src=baseline/opensearch-plugin/src
mkdir -p repo-classes
find "$src/main/java" -name '*.java' >sources
javac -J-Xmx768m -proc:none -Xlint:all,-processing,-serial,-path -Werror \
    -cp "lib/*:modules/lang-painless/*:repo/target/opensearch-dist/3.9.0/compile-only/*:shared/*" -d repo-classes @sources
cp -a "$src/main/resources/." repo-classes/
echo fips=false >repo-classes/accelerated-search-build.properties
p=plugins/accelerated-search
cp shared/*.jar "$src"/plugin-metadata/* "$p/"
sed -i 's/${version}/0.1.0/g;s/${opensearchVersion}/3.9.0/g' "$p/plugin-descriptor.properties"
jar cf "$p/lucene-rust-0.1.0.jar" -C repo-classes .
# No legacy plugin in this comparison. Keep the original home scripts intact.
ln -s repo-classes head-classes
bash repo/benchmarks/native-node/attribution/homes.sh
bash install.sh
cp repo/target/release/liblucene_ffi.so base32.so
cp base32.so original.so
cp repo-sec/plugins/accelerated-search/lucene-rust-0.1.0.jar original.jar
mkdir profile
(
 cd profile
 ln -s ../modules modules
 cp ../repo/benchmarks/native-node/attribution/{agent.sh,Agent.java,Meter.java} .
 bash agent.sh
)
