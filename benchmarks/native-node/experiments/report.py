"""Summarise trial pairs. Usage: python3 report.py [results]"""
import csv, json, math, statistics as stats, sys
from pathlib import Path

root = Path(sys.argv[1] if len(sys.argv)>1 else "results")
def rows(p):
    return [json.loads(l) for l in p.read_text().splitlines()]

def stages(name,borrow,alloc=False):
    return [{r['stage']:r for r in csv.DictReader(p.open())}
            for p in root.glob(f"stage-{name}-{str(borrow).lower()}-{str(alloc).lower()}-*.csv")]

for name in ['base','sink']:
    for borrow in [False,True]:
        runs=stages(name,borrow)
        assert len(runs)==3
        a,=stages(name,borrow,True)
        for k in runs[0]:
            if (name!='base' or borrow) and k!='planned_fetch':
                continue
            v=[int(x[k]['median_ns']) for x in runs]
            b=stats.median(int(x[k]['jvm_bytes']) for x in runs)
            print(name,int(borrow),k,int(stats.median(v)),min(v),max(v),b,a.get(k,{}).get('native_bytes','-'))

print('variant engine request clients pace req/s p95_ms p99_ms peak_MiB jvm_KiB native_KiB combined_KiB')
for p in sorted(root.glob('*-bench.jsonl')):
    if 'profile' in p.name:
        continue
    t=rows(p)
    a=rows(p.with_name(p.name.replace('-bench','-alloc')))
    def key(x):
        return (x['variant'],x['engine'],x['shape'],x['clients'],x['paced'])
    assert {key(x) for x in a}=={key(x) for x in t}
    for m in a:
        runs=[x for x in t if key(x)==key(m)]
        assert len(runs)==2
        for x in [*runs,m]:
            assert x['errors']==0
            assert x['accelerated']==(x['calls']*4 if x['engine']=='native' else 0)
            assert x['native_fetches']==(x['calls']*256 if x['engine']=='native' and x['shape']=='slow_fetch' else 0)
        lat=sorted(v for x in runs for v in x['latency_ms'])
        assert len(lat)==512
        rps=len(lat)/sum(x['seconds'] for x in runs)
        p95,p99=[lat[math.ceil(len(lat)*q)-1] for q in (.95,.99)]
        peak=max(x['peak_rss'] for x in runs)/1048576
        heap,native=[m[k]/m['calls']/1024 for k in ['jvm_bytes','native_bytes']]
        print(*key(m),*(round(n,2) for n in [rps,p95,p99,peak,heap,native,heap+native]))
