#!/bin/bash
cpu=$1; shift
for x in "$@"; do taskset -c $cpu python3 /tmp/scripts/patterns_run.py $x ~/.cache/patterns/idx/$x 6 10 /tmp/runs/pat/$x.json >> /tmp/runs/pat/log-$cpu.txt 2>&1; done
