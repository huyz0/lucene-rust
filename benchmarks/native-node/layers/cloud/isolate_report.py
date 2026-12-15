"""Per-fork medians for the four query/fetch combinations, with a stock reference."""
import csv
import sys
import statistics as st

groups = {}
for filename in sys.argv[1:]:
    with open(filename) as f:
        for r in csv.DictReader(f):
            if r['stage'] != 'measure':
                continue
            arm = 'stock' if r['mode'] == 'stock' else r['arm']
            group = groups.setdefault((r['fork'], r['shape']), {})
            rates = group.setdefault(arm, [])
            rates.append([1e9*int(r['calls'])/int(r['elapsed_ns']),
                          int(r['sum_ns'])/int(r['calls'])/1e6,
                          *(int(r[k+'_ns'])/1e6 for k in ('p50','p95','p99')),
                          int(r['cpu_ns'])/int(r['all_calls'])/1e6, int(r['hwm_kib'])/1024])
writer = csv.writer(sys.stdout, lineterminator='\n')
writer.writerow(['fork','shape','arm','windows','rps','mean_ms','p50_ms','p95_ms','p99_ms','cpu_ms','hwm_mib',
                 'vs_stock','vs_disabled'])
for (fork, shape), group in sorted(groups.items()):
    assert set(group) == {'stock','00','10','01','11'}
    metrics = {arm: [st.median(col) for col in zip(*rows)] for arm, rows in group.items()}
    for arm, values in sorted(metrics.items()):
        writer.writerow([fork,shape,arm,len(group[arm]),*(round(v,4) for v in values),
                         *(round(values[0]/metrics[ref][0],4) for ref in ('stock','00'))])
