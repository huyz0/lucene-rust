#!/bin/bash
# fresh.sh runs bin0 bin1 idx:key...
R=$1; b0=$2; b1=$3; shift 3
for x in "$@"; do i=${x%%:*}; k=${x#*:}; l=$(grep -F "$k	" /tmp/ab/$i.cases | head -1)
 q=$(echo "$l" | cut -f2); m=$(echo "$l" | cut -f3); lim=$(echo "$l" | cut -f4)
 echo "== $i $k"; MODE="$m" /tmp/scripts/mp50.sh $i "$q" $lim $R $b0 $b1 | sort
done
