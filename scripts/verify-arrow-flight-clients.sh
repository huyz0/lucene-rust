#!/usr/bin/env bash
# Standalone Java transport check. The host is synthetic and listens only on loopback.
# Use JDK 25 for the Java code and a Gradle-compatible JDK for deps/gradlew.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
deps/gradlew -p deps --no-daemon --max-workers=1 -q fetch -Pgroups=flight -PoutDir="$work/lib"
deps/gradlew -p deps --no-daemon --max-workers=1 -q fetch -Pgroups=flight-jdbc -PoutDir="$work/jdbc"
jdk="${JAVA_HOME_25_X64:-${JAVA_HOME_25_ARM64:-${JAVA_HOME:?set JAVA_HOME or JAVA_HOME_25_X64}}}"
mapfile -t sources < <(find connectors/flight/src -name '*.java' | sort)
# Arrow's binary annotations include optional Checker Framework types.
"$jdk/bin/javac" --release 25 -Xlint:all,-classfile,-processing,-serial -Werror \
    -cp "$work/lib/*" -d "$work/classes" "${sources[@]}"
"$jdk/bin/java" -Xmx256m -XX:MaxDirectMemorySize=256m -XX:ActiveProcessorCount=2 \
    --sun-misc-unsafe-memory-access=allow -Dio.netty.tryUnsafe=true \
    --add-opens=java.base/java.nio=ALL-UNNAMED --enable-native-access=ALL-UNNAMED \
    -cp "$work/classes:$work/lib/*" org.accelerated.lucene.flight.QueryProducerTest
# A throwaway loopback key serves both ends of this synthetic mTLS check.
openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj /CN=localhost \
    -addext 'subjectAltName=IP:127.0.0.1,DNS:localhost' -keyout "$work/key.pem" -out "$work/cert.pem"
openssl pkcs12 -export -out "$work/fixture.p12" -in "$work/cert.pem" -inkey "$work/key.pem" -passout pass:fixture
"$jdk/bin/java" -Xmx256m -XX:MaxDirectMemorySize=256m -XX:ActiveProcessorCount=2 \
    --sun-misc-unsafe-memory-access=allow -Dio.netty.tryUnsafe=true \
    --add-opens=java.base/java.nio=ALL-UNNAMED --enable-native-access=ALL-UNNAMED \
    -cp "$work/classes:$work/lib/*" org.accelerated.lucene.flight.NodeServiceTest "$work" "${FLIGHT_PYTHON:-python3}" "$work/jdbc/flight-sql-jdbc-driver-19.0.0.jar"
