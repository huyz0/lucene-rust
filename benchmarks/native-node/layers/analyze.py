import csv, itertools, statistics, sys
from collections import defaultdict
from pathlib import Path
from math import exp,log

root=Path(sys.argv[1] if len(sys.argv)>1 else 'measurements')
data={}
warm=defaultdict(list)
for file in root.glob('*.csv'):
    for row in csv.DictReader(file.open()):
        m=row['mode']; layer=row['layer']; shape=row['shape']
        f=int(row['fork']); n=int(row['clients'])
        calls=int(row['calls'])
        rate=calls*1e9/int(row['elapsed_ns'])
        if m in ('standard','enhanced'):
            assert int(row['query'])==int(row['all_calls']) and int(row['query'])>=calls
        if row['stage']=='warm':
            warm[f,m,layer,shape].append(rate)
            continue
        assert row['stage']=='measure' and int(row['elapsed_ns'])>=4000000000 and calls>=n
        k=(f,m,layer,shape,n)
        assert k not in data
        data[k]=(rate,int(row['sum_ns'])/calls/1e6,int(row['p95_ns'])/1e6,int(row['p99_ns'])/1e6)
med=statistics.median
def ci(ratios):
    # Whole paired forks, never individual requests, are the resampling units.
    vals=sorted(exp(statistics.mean(draw)) for draw in itertools.product(list(map(log,ratios)),repeat=len(ratios)))
    return vals[int(len(vals)*.025)],vals[int(len(vals)*.975)]
def pair(layer,mode):
    if layer in ('core','ffm'): return 'lucene','core'
    return 'stock',layer
with (root.parent/'comparison.csv').open('w',newline='') as out:
    w=csv.writer(out)
    w.writerow('layer mode shape n java_rps accelerated_rps ratio ci_low ci_high java_mean_ms accelerated_mean_ms java_p95_ms accelerated_p95_ms java_p99_ms accelerated_p99_ms wins'.split())
    for layer,mode in [('core','engine'),('ffm','ffm')]+list(itertools.product(['node','https','grpc'],['standard','enhanced'])):
        base,source=pair(layer,mode)
        for shape,n in itertools.product(['count','page'],[1,8,32,64]):
            a=[data[i,base,source,shape,n] for i in range(1,6)]
            b=[data[i,mode,layer,shape,n] for i in range(1,6)]
            ratios=[y[0]/x[0] for x,y in zip(a,b)]
            g=exp(statistics.mean(map(log,ratios)))
            cols=[med(r[j] for r in group) for j in range(4) for group in (a,b)]
            w.writerow([layer,mode,shape,n,*[round(v,5) for v in [*cols[:2],g,*ci(ratios),*cols[2:]]],sum(t>1 for t in ratios)])
assert len(data)==480, len(data)
forks=defaultdict(list)
for (f,m,layer,s),rates in warm.items():
    assert len(rates)>=2
    forks[f,m].append(abs(rates[-1]/rates[-2]-1))
print(len(data),'cells;',len(forks),'processes;',sum(med(v)>.12 for v in forks.values()),'above warmup drift tolerance')
