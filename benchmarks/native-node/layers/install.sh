set -eu
javac -proc:none -cp "lib/*" -d node34 Meter.java BenchPlugin.java
for h in stock-sec repo-sec head-sec;do
 p=$h/plugins/layer-bench
 mkdir -p "$p"
 jar cf "$p/benchmark.jar" -C node34 bench
 cat >"$p/plugin-descriptor.properties" <<'DESC'
description=Disposable local benchmark
name=layer-bench
version=1.0.0
opensearch.version=3.9.0
java.version=25
classname=bench.BenchPlugin
has.native.controller=false
DESC
done
javac -proc:none -cp "repo-classes:lib/*:shared/*:modules/lang-painless/*:node34" -d runner LocalLayer.java
javac -proc:none -cp "lib/*:modules/transport-grpc/*:node34" -d runner Wire.java
