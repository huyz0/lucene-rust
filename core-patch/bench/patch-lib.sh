#!/bin/bash
# Builds a patched OpenSearch 3.9.0 lib/ without a Gradle build of OpenSearch: compiles the patched
# core sources against the stock jars and updates the server jar with them.
#   bench/patch-lib.sh <OS_HOME> <out-lib-dir>
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
OS_HOME=$1 OUT=$2
WORK=$(mktemp -d)
B=https://raw.githubusercontent.com/opensearch-project/OpenSearch/3.9.0/server/src/main/java/org/opensearch
for f in index/fieldvisitor/FieldsVisitor.java search/SearchHits.java search/SearchHit.java \
         rest/action/search/RestSearchAction.java rest/action/search/RestMultiSearchAction.java \
         rest/action/search/RestSearchScrollAction.java action/search/SearchTransportService.java; do
  mkdir -p "$WORK/server/src/main/java/org/opensearch/$(dirname $f)"
  curl -sSfL -o "$WORK/server/src/main/java/org/opensearch/$f" "$B/$f"
done
(cd "$WORK" && git init -q && git apply "$HERE/../opensearch-3.9.0-fetch-visitor.patch" "$HERE/../opensearch-3.9.0-release-hooks.patch")
mkdir -p "$WORK/classes"
env -u _JAVA_OPTIONS "$OS_HOME/jdk/bin/javac" -proc:none -nowarn -d "$WORK/classes" -cp "$OS_HOME/lib/*" \
  $(find "$WORK/server" -name '*.java')
rm -rf "$OUT" && cp -r "$OS_HOME/lib" "$OUT"
(cd "$WORK/classes" && env -u _JAVA_OPTIONS "$OS_HOME/jdk/bin/jar" uf "$OUT/opensearch-3.9.0.jar" $(find . -name '*.class'))
rm -rf "$WORK"
echo "patched lib in $OUT"
