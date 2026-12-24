#!/bin/bash
# ab_group.sh cpu tag bin0 bin1 -- names...
cpu=$1; tag=$2; b0=$3; b1=$4; shift 4
mkdir -p /tmp/ab/$tag
for x in "$@"; do taskset -c $cpu python3 /tmp/scripts/ab.py $x /tmp/ab/$x.cases /tmp/ab/$tag/$x.json $b0 $b1 > /tmp/ab/$tag/$x.txt 2>&1; done
