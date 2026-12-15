"""Within-JVM paired ratios, one row per JVM. Repetitions share process state."""
import csv
import random
import statistics as st
import sys

writer=csv.writer(sys.stdout,lineterminator='\n')
writer.writerow(['fork','variant','layer','clients','shape','pairs','wins','ratio','low','high','p95_ratio','p99_ratio',
                 'java_cpu_ms','native_cpu_ms','java_rps','native_rps'])
for path in sys.argv[1:]:
    groups={}
    with open(path) as f:
        for r in csv.DictReader(f):
            if r['stage']!='measure':
                continue
            key=tuple(r[k] for k in ('fork','variant','layer','clients','shape'))
            arms=groups.setdefault(key,{}).setdefault(r['pair'],{})
            assert r['enabled'] not in arms
            arms[r['enabled']]=(1e9*int(r['calls'])/int(r['elapsed_ns']),int(r['p95_ns']),int(r['p99_ns']),
                                int(r['cpu_ns'])/int(r['all_calls'])/1e6)
    for key,pairs in groups.items():
        def ratios(col):
            return [p['1'][col]/p['0'][col] for p in pairs.values()]
        rng=random.Random(41)
        speed=ratios(0)
        samples=sorted(st.geometric_mean(rng.choices(speed,k=len(speed))) for _ in range(10000))
        interval=[samples[250],samples[9749]] if len(speed)>1 else [None,None]
        metrics=[st.geometric_mean(speed),*interval,st.geometric_mean(ratios(1)),st.geometric_mean(ratios(2)),
                 *(st.median(p[arm][col] for p in pairs.values()) for col in (3,0) for arm in ('0','1'))]
        writer.writerow([*key,len(speed),sum(x>1 for x in speed),*('' if x is None else round(x,4) for x in metrics)])
