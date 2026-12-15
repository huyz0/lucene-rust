#!/usr/bin/env bash
# Soak test of the accelerated engine on real multi-node clusters, no Docker needed:
# opensearch-plugin/e2e/soak.py runs 3-node clusters made of tarball distributions under
# write+search load and checks acknowledged writes, shard copies and a query matrix against
# stock OpenSearch. Scenarios: restarts, upgrade (2.19.6 -> 3.9.0 rolling), plugin_swap
# (remove and re-add the plugin), snapshot, ccr (follower on this plugin's engine).
#
#   scripts/soak.sh prepare          # download tarballs, build accelerated-search, lay out $SOAK_DIR
#   scripts/soak.sh run [scenario]   # scenario or `all` (default); each takes 5-14 minutes
#
# Needs root (nodes run as user `osk`, created if missing), 4 cores and 12 GB free, cargo,
# gradle. Each scenario prints findings and exits non-zero if any.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
SOAK_DIR="${SOAK_DIR:-$HOME/soak}"
export SOAK_DIR
OS=3.9.0
OLD=2.19.6
KEEP="opensearch-job-scheduler opensearch-knn opensearch-cross-cluster-replication"

lean() { # dir
    for p in "$1"/plugins/*; do case " $KEEP " in *" $(basename "$p") "*) ;; *) rm -rf "$p" ;; esac; done
}

prepare() {
    id osk >/dev/null 2>&1 || useradd -m -s /bin/bash osk
    mkdir -p "$SOAK_DIR" && cd "$SOAK_DIR"
    for v in $OS $OLD; do
        [[ -f opensearch-$v-linux-x64.tar.gz ]] || curl -sSfLO "https://artifacts.opensearch.org/releases/bundle/opensearch/$v/opensearch-$v-linux-x64.tar.gz"
    done
    mkdir -p dist2 dist39
    tar xzf opensearch-$OLD-linux-x64.tar.gz -C dist2 --strip-components=1
    tar xzf opensearch-$OS-linux-x64.tar.gz -C dist39 --strip-components=1
    tar xzf opensearch-$OS-linux-x64.tar.gz -C dist39 --strip-components=1 opensearch-$OS/agent
    cd - >/dev/null
    export JAVA_HOME_25_X64="$SOAK_DIR/dist39/jdk"
    # Stage shared ML jars and transport modules before trimming the test nodes.
    OPENSEARCH_VERSION="$OS" OPENSEARCH_DIST_SRC="$SOAK_DIR/dist39" bash scripts/opensearch-dist.sh
    lean "$SOAK_DIR/dist2"
    lean "$SOAK_DIR/dist39"
    gradle --no-daemon -q -p opensearch-plugin bundlePlugin -PcargoProfile=release
    ZIP=$(ls opensearch-plugin/build/distributions/accelerated-search-*.zip)
    cp -r "$SOAK_DIR/dist39" "$SOAK_DIR/dist39p"
    rm -rf "$SOAK_DIR/dist39p/plugins/opensearch-knn"   # the plugin serves k-NN itself (engine `extended`)
    JAVA_HOME="$SOAK_DIR/dist39p/jdk" "$SOAK_DIR/dist39p/bin/opensearch-plugin" install --batch "file://$PWD/$ZIP"
    # The bundled cross-cluster-replication plugin stays installed on both clusters.
    chmod -R go+rX "$SOAK_DIR"/dist*
}

case "${1:-run}" in
    prepare) prepare ;;
    run) exec python3 -u opensearch-plugin/e2e/soak.py "${2:-all}" ;;
    *) echo "usage: $0 prepare | run [scenario]" >&2; exit 2 ;;
esac
