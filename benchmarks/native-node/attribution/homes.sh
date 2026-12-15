set -eo pipefail
umask 077
python3 - <<'PY' >env32.sh
import secrets
for key in ['ADMIN','READER']:
 print('export PRESSURE_'+key+'_PASSWORD=Ab5!'+secrets.token_hex(22))
PY
source env32.sh
export PYTHONPATH="$PWD/repo/opensearch-plugin/e2e"
for h in stock-local stock-sec; do
 mkdir -p "$h"/{plugins,logs}
 cp -al agent bin modules lib jdk "$h/"
 cp -a config "$h/"
 cp -a plugins/opensearch-custom-codecs "$h/plugins/"
 sed -i 's|file=logs/gc.log:|file=logs/gc-%p.log:|g' "$h/config/jvm.options"
 if [[ $h == stock-sec ]]; then
   cp -a plugins/opensearch-security "$h/plugins/"
   python3 -c 'import ml_access,os,pathlib;ml_access.configure(pathlib.Path("stock-sec").resolve(),os.environ["PRESSURE_ADMIN_PASSWORD"])'
 fi
 (
 cd "$h"
 export OPENSEARCH_JAVA_HOME=$PWD/jdk
 if [[ ! -f config/opensearch.keystore ]]; then bin/opensearch-keystore create; fi
 )
done
for h in head-local head-sec repo-sec; do
 from=stock-${h#*-}
 mkdir -p "$h"/{logs,plugins}
 cp -al agent bin modules lib jdk "$h/"
 cp -a "$from/config" "$h/"
 cp -al "$from"/plugins/* "$h/plugins/"
 cp -a plugins/accelerated-search "$h/plugins/"
 (cd "$h"; export OPENSEARCH_JAVA_HOME=$PWD/jdk; python3 -c 'import base64,secrets;print(base64.b64encode(secrets.token_bytes(32)).decode())' | bin/opensearch-keystore add --stdin --force indices.store.encrypted.local_key)
 jar uf "$h"/plugins/accelerated-search/lucene-rust-*.jar -C "${h%-*}-classes" org
done
df -h .