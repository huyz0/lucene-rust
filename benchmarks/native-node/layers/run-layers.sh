set -eo pipefail
test "$PWD" = /tmp/hot
export PATH=$PWD/jdk/bin:$PATH
source env32.sh
unset JAVA_OPTS
export PYTHONPATH=$PWD/repo/benchmarks/native-node:$PWD/repo/opensearch-plugin/e2e

python3 -u layers.py "$@"