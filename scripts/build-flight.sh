#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
jdk="${JAVA_HOME_25_X64:-${JAVA_HOME_25_ARM64:-${JAVA_HOME:?}}}"
deps/gradlew -p deps --no-daemon --max-workers=1 -q fetch -Pgroups=flight,flight-node-memory -PoutDir="$work/lib"
mapfile -t sources < <(find connectors/flight/src/main -name '*.java' | sort)
"$jdk/bin/javac" --release 25 -Xlint:all,-classfile,-processing,-serial -Werror \
    -cp "$work/lib/*" -d "$work/classes" "${sources[@]}"
mkdir -p "$1"
"$jdk/bin/jar" cf "$1/flight-service.jar" -C "$work/classes" .
cp "$work"/lib/{arrow-format-*,arrow-vector-*,arrow-memory-core-*,arrow-memory-unsafe-*,flatbuffers-*,flight-*,grpc-protobuf*,protobuf-*,proto-google-*,jackson-*,netty-buffer-*,netty-common-*,commons-codec-*,slf4j-api-*,gson-*}.jar "$1/"
