# Confirmed findings and fixes

[confirmed.tsv](confirmed.tsv) records the original claims. [resolutions.tsv](resolutions.tsv) tracks fixes by the same stable ID. Use the version on `main` to see merged fixes. Each fix PR adds its own rows with the change and a regression test. Keep pending observations out of both the fix queue and the resolution list.

From this directory, list the remaining confirmed findings in priority order.

```sh
awk -F '\t' 'NR == FNR { if ($2 == "fixed") done[$1] = 1; next }
  FNR > 1 && !($1 in done) { print $2, $1, $4 }' resolutions.tsv confirmed.tsv | sort -s -k1,1
```
