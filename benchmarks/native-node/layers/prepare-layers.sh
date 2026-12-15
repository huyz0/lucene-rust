set -eo pipefail
test "$PWD" = /tmp/hot
source env32.sh
unset JAVA_OPTS
export PYTHONPATH=$PWD/repo/benchmarks/native-node:$PWD/repo/opensearch-plugin/e2e

python3 -u fixture.py
java -XX:ActiveProcessorCount=6 -cp 'runner:repo-classes:lib/*:modules/lang-painless/*:shared/*:node34' org.lucenerust.opensearch.LocalLayer prepare "$(cat index-path)"
bash engine.sh