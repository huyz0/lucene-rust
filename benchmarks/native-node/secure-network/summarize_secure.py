"""Validate benchmark evidence and summarize equal-size request batches."""
from pathlib import Path
from statistics import mean, median
from collections import defaultdict
import json
import csv
import sys

root = Path(sys.argv[1] if len(sys.argv) > 1 else 'results')
assert __debug__
print('label clients shape via-relay calls rps mean_ms p95_ms p99_ms cpu_ms tx_kB response_kB')
for label in ['stock','standard','enhanced','repeat','baseline','direct-buffer','visitor','combined','compressed']:
    groups = defaultdict(list)
    for line in (root/(label+'.jsonl')).read_text().splitlines():
        r = json.loads(line)
        assert r['label'] == label and r['calls'] == 128
        assert r['query'] == (0 if label == 'stock' else 512)
        assert r['fetch'] == (0 if label == 'stock' or r['shape']=='count' else 32768)
        groups[r['clients'],r['shape'],r['relay']].append(r)
    dual = label in ('enhanced','repeat')
    checks = (root/(label+'.txt')).read_text().splitlines()
    assert 'HTTPS verified' in checks
    for port in ([19840,19640] if dual else [19840]):
        assert f'{port} verified HTTP_2 TLSv1.3' in checks
    for port in ([19741,19641] if dual else [19741]):
        assert any(line.startswith(f'grpc {port} mean ') for line in checks)
        assert f'stream UNIMPLEMENTED {port}' in checks or f'stream verified {port}' in checks
    expected = {(n,s,r) for n in [1,8] for s in ('count','page','paced','ids','projected')
                for r in ([False,True] if dual and s not in ('ids','projected') else [False])}
    assert set(groups) == expected
    for (n,s,relay), rows in groups.items():
        assert len(rows) == (2 if dual and s not in ('ids','projected') else 1)
        values = [1/mean(1/r['rps'] for r in rows)]
        values.extend(mean(r[k] for r in rows) for k in ('mean_ms','p95_ms','p99_ms'))
        values.append(mean(sum(r['process_cpu_ms']) for r in rows))
        values.extend(mean(r[k] for r in rows)/1000 for k in ('transport_tx_inclusive','response_bytes'))
        print(label,n,s,int(relay),len(rows)*128,*[round(v,2) for v in values])
for cpu in ('x86-64','x86-64-v3'):
    with (root/(cpu+'-byte.csv')).open() as f:
        ns = defaultdict(list)
        for row in csv.DictReader(f):
            if row['bytes']=='1024' and row['hi']=='127':
                ns[row['operation']].append(float(row['ns']))
        print(cpu,'1024/127 ns',*[median(ns[str(i)]) for i in range(4)])
