"""Aggregate per-window clean data and exclusive agent times in separate files."""
import argparse
import csv
import json
import math
from pathlib import Path
import statistics as st


def phases(folder, output):
    with output.open('w') as dst:
        out = csv.writer(dst, lineterminator='\n')
        out.writerow(['fork','arm','shape','clients','phase','calls','wall_us','cpu_us','allocated_bytes',
                      'arraycopy_bytes','segment_bytes'])
        for file in sorted(folder.glob('*.jsonl')):
            for line in file.read_text().splitlines():
                row = json.loads(line)
                assert row['route'] == 'node'
                for phase, totals in row['phases'].items():
                    calls, wall, cpu, alloc, arrays, segments = totals
                    if any(totals):
                        out.writerow([row['fork'],row['arm'],row['shape'],row['clients'],phase,
                                      *(round(v/row['requests'],4) for v in
                                        [calls,wall/1000,cpu/1000,alloc,arrays,segments])])


def interval(forks):
    # Two independent blocks under a normal model for paired log ratios.
    # With one degree of freedom this is a sensitivity check only.
    if len(forks) != 2:
        return ['', '']
    logs = list(map(math.log, forks))
    half = 12.706204736 * st.stdev(logs) / math.sqrt(2)
    return [round(math.exp(st.mean(logs) + sign * half), 5) for sign in (-1, 1)]


def clean(folder, output):
    groups = {}
    for file in sorted(folder.glob('*.csv')):
        with file.open() as f:
            for row in csv.DictReader(f):
                if row['stage'] != 'measure':
                    continue
                key = tuple(row[k] for k in ('layer','shape','clients','arm'))
                rep = (row['fork'],row['rep'])
                samples = groups.setdefault(key,{})
                assert rep not in samples and 0 <= int(row['batched']) <= int(row['fetch'])
                n = int(row['calls'])
                samples[rep] = [1e9*n/int(row['elapsed_ns']), int(row['sum_ns'])/n/1e6,
                                *(int(row[k+'_ns'])/1e6 for k in ['p50','p95','p99']),
                                int(row['cpu_ns'])/int(row['all_calls'])/1e6, int(row['hwm_kib'])/1024]
    with output.open('w') as dst:
        out = csv.writer(dst, lineterminator='\n')
        out.writerow(['layer','shape','clients','arm','rps','mean_ms','p50_ms','p95_ms','p99_ms','cpu_ms','hwm_mib',
                      'vs_stock','vs_before','cpu_vs_stock','cpu_vs_before','stock_min','stock_max','before_min','before_max',
                      'stock_low95','stock_high95','before_low95','before_high95'])
        for key, rows in sorted(groups.items()):
            def contrast(arm, col):
                ref = groups[key[:-1]+(arm,)]
                assert ref.keys() == rows.keys()
                forks = sorted({fork for fork, _ in rows})
                return [st.geometric_mean(rows[k][col] / ref[k][col] for k in rows if k[0] == fork) for fork in forks]
            stock, before = contrast('stock',0), contrast('before',0)
            metrics = [*(st.median(col) for col in zip(*rows.values())),st.geometric_mean(stock),
                       st.geometric_mean(before),st.geometric_mean(contrast('stock',5)),
                       st.geometric_mean(contrast('before',5)),min(stock),max(stock),min(before),max(before)]
            out.writerow([*key,*(round(x,5) for x in metrics),*interval(stock),*interval(before)])


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('folder',type=Path)
    cli.add_argument('output',type=Path)
    cli.add_argument('--profile',action='store_true')
    args = cli.parse_args()
    (phases if args.profile else clean)(args.folder,args.output)
