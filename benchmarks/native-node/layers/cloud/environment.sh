# Source from /tmp/hot for each run.
test "$PWD" = /tmp/hot || return 1
source env32.sh
unset JAVA_TOOL_OPTIONS JAVA_OPTS
export PATH="$PWD/jdk/bin:$PATH"
export PYTHONPATH="$PWD/repo/benchmarks/native-node:$PWD/repo/opensearch-plugin/e2e"
export LAYER_CPU=0-2 WIRE_CPU=3
