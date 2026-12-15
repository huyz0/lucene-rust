set -eo pipefail
test "$PWD" = /tmp/hot
export PATH=$PWD/jdk/bin:$PATH DEFAULT_BUFFER=1
one() {
  export LABEL=$1
  bash run-secure.sh "$2" sec timing >"$LABEL.log" 2>&1 || {
    tail -14 "$LABEL.log"
    exit 1
  }
  tail -1 "$LABEL.log"
}
export RELAY=0
one stock stock
one standard standard
python3 overlay.py direct-buffer
JFR=1 one direct-buffer enhanced
python3 overlay.py baseline
COMPRESS=1 one compressed enhanced
RELAY=1 REVERSE=1 one repeat enhanced
