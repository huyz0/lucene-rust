"""Summarise paired runs without treating a warm process RSS as bytes per request."""
import csv
import json
import statistics
from pathlib import Path
from collections import defaultdict, Counter

root = Path(__file__).resolve().parent / 'policy-results'
data = defaultdict(list)
for path in sorted(root.glob('*.jsonl')):
    for line in path.read_text().splitlines():
        row = json.loads(line)
        if 'profile' in row['variant'] or row.get('target_rps'):
            continue
        key = (row['variant'],row['policy'],'count' if row['shape']=='count' else
               'paced' if row['paced'] else 'page',row['engine'])
        data[key].append(row)


def metric(rows, name, divisor=1):
    return round(statistics.median(r[name]/divisor for r in rows if name in r), 2)


with (root/'summary.csv').open('w',newline='') as f:
    out = csv.writer(f, lineterminator="\n")
    out.writerow(['trial','policy','case','engine','rps','p95_ms','p99_ms','peak_MiB','heap_B','native_B',
                  'total_B','query_fallback_fraction','native_fetches_per_call'])
    for key, rows in sorted(data.items()):
        bench = [r for r in rows if 'rps' in r]
        alloc = [r for r in rows if 'jvm_bytes' in r]
        assert len(bench) == 2 and len(alloc) == 1, key
        a = alloc[0]
        heap = a['jvm_bytes']/a['calls']
        native = a['native_bytes']/a['calls']
        out.writerow([*key,metric(bench,'rps'),metric(bench,'p95_ms'),metric(bench,'p99_ms'),
                      round(max(r['peak_rss'] for r in bench)/1048576,2),round(heap),round(native),round(heap+native),
                      a['fallback_rate'],a['native_fetches']/a['calls']])

with (root/'profile.csv').open('w',newline='') as f:
    out = csv.writer(f, lineterminator="\n")
    out.writerow(['variant','policy','node','event','category','weight','percent'])
    for path in sorted(root.glob('*-profile-*.csv')):
        groups = defaultdict(Counter)
        for node,kind,group,amount in csv.reader(path.open()):
            if node not in ('0','1','2'):
                continue
            for index in [node,'cluster']:
                groups[index,kind][group] += int(amount)
        for (node,kind),counts in groups.items():
            for category,value in counts.most_common():
                out.writerow([path.stem.split('-')[0],path.stem.split('-')[-1],node,kind,category,value,round(100*value/max(1,sum(counts.values())),2)])

with (root/'scheduled.csv').open('w',newline='') as f:
    out = csv.writer(f, lineterminator="\n")
    metrics = ['variant','rep','engine','target_rps','rps','p95_ms','p99_ms','peak_rss']
    out.writerow(metrics)
    for path in sorted(root.glob('*-fixed-bench.jsonl')):
        for row in map(json.loads,path.read_text().splitlines()):
            out.writerow([row[k] for k in metrics])
