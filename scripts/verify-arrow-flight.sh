#!/usr/bin/env bash
# Requires a built plugin zip, JDK 25, OpenSSL and the Python Flight client.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
deps/gradlew -p deps --no-daemon --max-workers=1 -q fetch -Pgroups=flight -PoutDir="$work/lib"
jdk="${JAVA_HOME_25_X64:-${JAVA_HOME_25_ARM64:-${JAVA_HOME:?set a JDK 25 home}}}"
mapfile -t sources < <(find connectors/flight/src -name '*.java' | sort)
"$jdk/bin/javac" --release 25 -Xlint:all,-classfile,-processing,-serial -Werror \
    -cp "$work/lib/*" -d "$work/classes" "${sources[@]}"
export FLIGHT_CLASSPATH="$work/classes:$work/lib/*"
if [[ ${1:-} == --benchmark ]]; then
    shift
    "${FLIGHT_PYTHON:-python3}" benchmarks/arrow-flight/bench.py "$@"
else
    "${FLIGHT_PYTHON:-python3}" opensearch-plugin/e2e/verify_arrow_flight.py
fi
