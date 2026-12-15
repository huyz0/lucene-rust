set -eo pipefail
test "$PWD" = /tmp/hot
export PATH=$PWD/jdk/bin:$PATH DEFAULT_BUFFER=1 RELAY=0
for mode in baseline visitor combined; do
  python3 overlay.py "$mode"
  LABEL="$mode" JFR=1 bash run-secure.sh enhanced sec timing >"$mode.log" 2>&1 || {
    tail -12 "$mode.log"
    exit 1
  }
  tail -1 "$mode.log"
done
python3 overlay.py baseline
