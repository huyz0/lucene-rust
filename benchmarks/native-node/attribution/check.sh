#!/bin/bash
set -eo pipefail
test "$PWD" = /tmp/hot
javac -proc:none -d checks QueryPhaseHarness.java
java $(cat opts32) -cp checks org.opensearch.search.query.QueryPhaseHarness
gcc -O2 -fno-builtin probe.c test.c -Wl,--wrap=memcpy -Wl,--wrap=memmove -o check-native
file=$(./check-native)
awk -F, '$1==1 && $2==1 && $5==513 && $6==1024 {ok=1} END {exit !ok}' "$file"
echo Native counters OK