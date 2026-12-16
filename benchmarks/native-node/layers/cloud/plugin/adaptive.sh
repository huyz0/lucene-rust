#!/usr/bin/env bash
# Isolate the source-disabled hint on the prior plugin with the experimental library.
set -euo pipefail
test "$PWD" = /tmp/hot
layer=benchmarks/native-node/layers/cloud/plugin
rev=3f1023cb151d5b08a0be7c291e9215b0cb81fc7d
src=$(mktemp -d "$PWD/adaptive.XXXXXXXX")
git -C repo archive "$rev" opensearch-plugin/src/main | tar -x -C "$src"
(
 cd "$src"
 git apply --include='*/AcceleratedSearchPlugin.java' "$OLDPWD/repo/$layer/experiment.patch"
 git apply "$OLDPWD/repo/$layer/adaptive.patch"
)
export PATH="$PWD/jdk/bin:$PATH"
unset JAVA_TOOL_OPTIONS
mkdir "$src/classes"
find "$src/opensearch-plugin/src/main/java" -name '*.java' >"$src/files"
javac -J-Xmx768m -proc:none -Xlint:all,-processing,-serial,-path -Werror \
    -cp "lib/*:modules/lang-painless/*:repo/target/opensearch-dist/3.9.0/compile-only/*:shared/*" -d "$src/classes" @"$src/files"
cp -a "$src/opensearch-plugin/src/main/resources/." "$src/classes/"
echo fips=false >"$src/classes/accelerated-search-build.properties"
jar cf adaptive.jar -C "$src/classes" .
