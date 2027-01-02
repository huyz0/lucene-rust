#!/usr/bin/env bash
# Extracts lib/ and the Painless and gRPC compile dependencies of the pinned OpenSearch distribution, for
# opensearch-plugin/'s build to compile against. No Docker: the distribution is the release
# tarball (downloaded once into $NODE_HOME, ~/os-native by default, by nodectl.py).
#
# The plugin must match its node's exact version, and the tarball is the distribution the
# end-to-end tests run -- so compiling against its own jars means the build and the node cannot
# disagree, and the build needs no Maven repository.
#
# The tarball's bundled JDK 25 is also registered as a Gradle toolchain (the plugin needs JDK 25,
# Gradle 8.14 itself runs on 21) unless ~/.gradle/gradle.properties or JAVA_HOME_25_X64 already
# names one.
#
#   scripts/opensearch-dist.sh            # -> target/opensearch-dist/3.9.0/lib
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

VERSION="${OPENSEARCH_VERSION:-3.9.0}"
OUT="target/opensearch-dist/${VERSION}"

SPI="modules/lang-painless/opensearch-scripting-painless-spi-${VERSION}.jar"
PAINLESS="modules/lang-painless/lang-painless-${VERSION}.jar"
SHARED=("common-utils-${VERSION}.0.jar" json-path-2.9.0.jar json-smart-2.5.2.jar accessors-smart-2.5.2.jar slf4j-api-1.7.36.jar)
SHARED+=(olcut-core-5.2.1.jar olcut-config-protobuf-5.2.1.jar libsvm-3.25.jar
         randomcutforest-{core,parkservices}-3.0-rc3.jar protostuff-{api,collectionschema,core,runtime}-1.8.0.jar)
for module in core math common-sgd common-libsvm clustering-core clustering-kmeans classification-core classification-sgd \
              regression-core regression-sgd anomaly-core anomaly-libsvm util-onnx util-infotheory; do
    SHARED+=("tribuo-$module-4.2.1.jar")
done
REST_CLIENT="opensearch-rest-client-${VERSION}.jar"
complete=true
# Test oracle only. These jars stay outside the Acc plugin bundle.
SECURITY_TEST=(opensearch-security-${VERSION}.0.jar guava-33.7.1-jre.jar jackson-annotations-2.22.jar ldaptive-1.2.3.jar)
for jar in "${SECURITY_TEST[@]}"; do
    [[ -f "$OUT/security-test/$jar" ]] || complete=false
done
GRPC="modules/transport-grpc"
[[ -f "$OUT/$GRPC/transport-grpc-spi-${VERSION}.jar" ]] || complete=false
compgen -G "$OUT/$GRPC/grpc-api-*.jar" > /dev/null || complete=false
compgen -G "$OUT/$GRPC/protobufs-*.jar" > /dev/null || complete=false
[[ -f "$OUT/compile-only/$REST_CLIENT" ]] || complete=false
for jar in "${SHARED[@]}"; do
    [[ -f "$OUT/shared/$jar" ]] || complete=false
done
if [[ -f "$OUT/lib/opensearch-${VERSION}.jar" && -f "$OUT/$SPI" && -f "$OUT/$PAINLESS" && "$complete" == true ]]; then
    echo "opensearch-dist: $OUT/lib already present"
else
    if [[ -n "${OPENSEARCH_DIST_SRC:-}" ]]; then
        src="$OPENSEARCH_DIST_SRC"
    else
        src=$(python3 - <<PY
import sys
sys.path.insert(0, "opensearch-plugin/e2e")
import nodectl
print(nodectl.pristine("${VERSION}"))
PY
)
    fi
    rm -rf "$OUT"
    mkdir -p "$OUT/modules"
    cp -r "$src/lib" "$OUT/lib"
    # Painless (its SPI, which the k-NN allowlist extension compiles against, and the module itself,
    # whose front end the native Painless runtime takes its IR from).
    cp -r "$src/modules/lang-painless" "$OUT/modules/lang-painless"
    mkdir -p "$OUT/$GRPC"
    cp "$src/$GRPC/transport-grpc-spi-${VERSION}.jar" "$src/$GRPC"/grpc-api-*.jar "$src/$GRPC"/protobufs-*.jar "$OUT/$GRPC/"
    # Shared libraries for the identity codec, JSONPath and training. No stock plugin classes.
    mkdir -p "$OUT/security-test"
    for jar in "${SECURITY_TEST[@]}"; do
        cp "$src/plugins/opensearch-security/$jar" "$OUT/security-test/"
    done
    mkdir -p "$OUT/shared"
    mkdir -p "$OUT/compile-only"
    cp "$src/plugins/opensearch-ml/$REST_CLIENT" "$OUT/compile-only/"
    for jar in "${SHARED[@]}"; do
        cp "$src/plugins/opensearch-ml/$jar" "$OUT/shared/"
    done
    echo "opensearch-dist: extracted $(ls "$OUT/lib" | wc -l) jars to $OUT/lib"
fi

if [[ -z "${JAVA_HOME_25_X64:-}" && -z "${JAVA_HOME_25_ARM64:-}" ]] && ! grep -qs 'installations.paths' ~/.gradle/gradle.properties; then
    jdk=$(python3 -c "import sys; sys.path.insert(0,'opensearch-plugin/e2e'); import nodectl; print(nodectl.pristine('${VERSION}'))")/jdk
    mkdir -p ~/.gradle
    echo "org.gradle.java.installations.paths=$jdk" >> ~/.gradle/gradle.properties
    echo "opensearch-dist: registered $jdk as a Gradle toolchain"
fi
