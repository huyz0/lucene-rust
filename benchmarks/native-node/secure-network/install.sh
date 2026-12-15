set -eu
rustc --edition=2021 -O -Dwarnings --crate-type cdylib secure_relay.rs -o relay.so
javac -proc:none -cp "lib/*:modules/transport-grpc/*" SecureSearch.java HttpCheck.java Allocations.java
javac -proc:none -cp "lib/*" -d relay-classes RelayPlugin.java
for h in stock-sec repo-sec head-sec; do
 p="$h/plugins/loopback-bench"
 mkdir -p "$p"
 jar cf "$p/relay.jar" -C relay-classes bench
 cat >"$p/plugin-descriptor.properties" <<'DESC'
description=Disposable sbx loopback benchmark
name=loopback-bench
version=1.0.0
opensearch.version=3.9.0
java.version=25
classname=bench.RelayPlugin
has.native.controller=false
DESC
done
