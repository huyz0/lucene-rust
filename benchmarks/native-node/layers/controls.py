"""Secondary controls and warmup diagnostics. Leave the original comparison unchanged."""
from pathlib import Path
import csv
import statistics
from collections import defaultdict
from math import exp,log

groups=defaultdict(dict)
warm=defaultdict(lambda:defaultdict(list))
for dirname in ['measurements','sensitivity']:
    for path in sorted(Path(dirname).glob('*.csv')):
        for r in csv.DictReader(path.open()):
            m=r['mode']
            if dirname=='sensitivity' and m=='standard':
                m='repeat'
            f=int(r['fork'])
            k=(m,r['layer'],r['shape'],int(r['clients']))
            rate=int(r['calls'])*1e9/int(r['elapsed_ns'])
            if r['stage']=='warm':
                warm[m,f][k].append(rate)
                continue
            if m in ('enhanced','standard','repeat'):
                assert r['query']==r['all_calls'] and int(r['fetch'])==0
            assert f not in groups[k]
            groups[k][f]=rate

with open('stability.csv','w',newline='') as file:
    w=csv.writer(file)
    w.writerow(['mode','fork','warm_seconds','median_final_change','within_12pct'])
    for (m,f),g in sorted(warm.items()):
        drift=statistics.median(abs(v[-1]/v[-2]-1) for v in g.values())
        windows,={len(v) for v in g.values()}
        w.writerow([m,f,30*windows,round(drift,5),int(drift<=.12)])

with open('controls.csv','w',newline='') as file:
    w=csv.writer(file)
    w.writerow(['mode','layer','shape','clients','reference','reference_rps','rps','paired_ratio','wins'])
    for (m,l,s,n),rates in sorted(groups.items()):
        if m in ('engine','ffm') and s=='page':
            reference='sequential'
            base=groups[reference,'core',s,n]
        elif m=='sequential':
            reference='lucene'
            base=groups[reference,'core',s,n]
        elif m=='standard':
            reference='stock'
            base=groups[reference,l,s,n]
            rates={**rates,**groups['repeat',l,s,n]}
            m='standard_with_repeats'
        else:
            continue
        assert len(rates)==len(base)==5
        ratios=[rates[i]/base[i] for i in range(1,6)]
        w.writerow([m,l,s,n,reference,round(statistics.median(base.values()),2),
                    round(statistics.median(rates.values()),2),
                    round(exp(statistics.mean(map(log,ratios))),4),sum(v>1 for v in ratios)])
