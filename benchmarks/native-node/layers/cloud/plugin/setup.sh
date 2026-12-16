#!/usr/bin/env bash
# From the existing sealed cloud fixture, after prepare-layers.sh.
set -eu
test "$PWD" = /tmp/hot
layer=repo/benchmarks/native-node/layers
cp "$layer"/cloud/plugin/*.py .
cp "$layer"/BenchPlugin.java .
cp "$layer"/fixture.py .
javac -proc:none -cp 'lib/*' -d node34 Meter.java BenchPlugin.java
for home in stock-sec repo-sec; do
    jar cf "$home/plugins/layer-bench/benchmark.jar" -C node34 bench
done
cp "$layer"/../attribution/{Agent,Meter}.java profile/
(cd profile && bash agent.sh)
