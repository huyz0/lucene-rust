#!/usr/bin/env bash
# Compile the Java candidate after restoring the clean checkout. Reuse the original Rust library.
set -eo pipefail
test "$PWD" = /tmp/hot
export PATH="$PWD/jdk/bin:$PATH"
unset JAVA_TOOL_OPTIONS
jar_path=repo-sec/plugins/accelerated-search/lucene-rust-0.1.0.jar
mkdir -p candidate-classes
find repo/opensearch-plugin/src/main/java -name '*.java' >candidate-sources
javac -J-Xmx768m -proc:none -Xlint:all,-processing,-serial,-path -Werror \
    -cp "lib/*:modules/lang-painless/*:repo/target/opensearch-dist/3.9.0/compile-only/*:shared/*" -d candidate-classes @candidate-sources
cp -a repo/opensearch-plugin/src/main/resources/. candidate-classes/
echo fips=false >candidate-classes/accelerated-search-build.properties
jar cf candidate.jar -C candidate-classes .
cp candidate.jar "$jar_path"
cp original.so base32.so
