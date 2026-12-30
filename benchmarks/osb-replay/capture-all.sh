#!/bin/bash
# Captures every workload of the replay set on a plugin node, one fresh node per workload:
#
#   benchmarks/osb-replay/capture-all.sh LIB CORPORA OUT [WORKLOAD...]
#
# LIB is the liblucene_ffi.so the node runs (and the replay links), CORPORA the directory
# corpora.py filled, OUT where <workload>.bin and <workload>.log go. Needs the plugin node of
# benchmarks/native-node/native-node.sh (`native_setup` once), OSB_PYTHON (a Python with
# opensearch-benchmark, default python3) for the OSB workloads and WIKI_PYTHON (one with
# pyarrow, default python3) for Wikipedia. The OSB workloads repository is cloned at the
# pinned commit into WORKLOADS (default $OUT/.workloads).
set -euo pipefail
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
REPO=$(cd "$HERE/../.." && pwd)
LIB=$(realpath "$1"); CORPORA=$(realpath "$2"); OUT=$3; shift 3
OSB_COMMIT=a71703cd65ee3817dd541af1394cbb9a8674d83a
ALL="big5 clickbench geonames geopoint geopointshape geoshape http_logs nested noaa nyc_taxis percolator pmc terms_scale vectorsearch wiki"
OSB_PYTHON=${OSB_PYTHON:-python3}; WIKI_PYTHON=${WIKI_PYTHON:-python3}
mkdir -p "$OUT"; OUT=$(realpath "$OUT"); chmod 777 "$OUT"
WORKLOADS=${WORKLOADS:-$OUT/.workloads}
if [ ! -d "$WORKLOADS/.git" ]; then
  git init -q "$WORKLOADS"
  git -C "$WORKLOADS" fetch -q --depth 1 https://github.com/opensearch-project/opensearch-benchmark-workloads.git "$OSB_COMMIT"
  git -C "$WORKLOADS" checkout -q FETCH_HEAD
fi
source "$REPO/benchmarks/native-node/native-node.sh"
set +e
DATA=${DATA:-$OUT/.node}
failed=0
for w in ${@:-$ALL}; do
  cap=$OUT/$w.bin
  rm -f "$cap"; touch "$cap"; chmod 666 "$cap"
  rm -rf "$DATA"
  export ACCELERATED_CAPTURE=$cap
  if ! native_start plugin "$DATA" "$LIB"; then echo "$w: the node did not start"; failed=1; continue; fi
  case $w in
    vectorsearch) (cd "$HERE" && python3 vectors.py "$cap") ;;
    terms_scale) (cd "$HERE" && python3 terms_scale.py "$cap") ;;
    wiki) (cd "$HERE" && "$WIKI_PYTHON" wiki.py "$CORPORA/wiki/train-00000-of-00041.parquet" "$OUT/.wiki" "$cap") ;;
    pmc) "$OSB_PYTHON" "$HERE/capture.py" "$WORKLOADS" "$w" "$CORPORA/$w" "$cap" --docs 5000 ;;
    geoshape) "$OSB_PYTHON" "$HERE/capture.py" "$WORKLOADS" "$w" "$CORPORA/$w" "$cap" --docs 6000 ;;
    *) "$OSB_PYTHON" "$HERE/capture.py" "$WORKLOADS" "$w" "$CORPORA/$w" "$cap" ;;
  esac 2> "$OUT/$w.log"
  rc=$?
  native_stop
  unset ACCELERATED_CAPTURE
  echo "$w: exit $rc, $(du -h "$cap" | cut -f1), $(tail -1 "$OUT/$w.log")"
  [ $rc = 0 ] || failed=1
done
rm -rf "$DATA"
exit $failed
