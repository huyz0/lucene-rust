"""Summarize short screens. Resample entire paired forks, never individual requests."""
import csv
from pathlib import Path
import random
import statistics
import sys


def summary(rows):
    rates = [1e9*int(r['calls'])/int(r['elapsed_ns']) for r in rows]
    metrics = [rates, [int(r['sum_ns'])/int(r['calls'])/1e6 for r in rows]]
    for key in ('p50_ns', 'p95_ns', 'p99_ns'):
        metrics.append([int(r[key])/1e6 for r in rows])
    if 'cpu_ns' in rows[0]:
        metrics.append([int(r['cpu_ns'])/int(r['all_calls'])/1e6 if int(r['all_calls'])>0 else None for r in rows])
        metrics.append([int(r['hwm_kib'])/1024 for r in rows])
    return [round(statistics.median(x),4) if None not in x else '' for x in metrics]


def contrast(rows, ref):
    if ref is None:
        return ['']*4
    assert rows.keys() == ref.keys()
    ratios = [int(r['calls'])*int(ref[k]['elapsed_ns'])/(int(r['elapsed_ns'])*int(ref[k]['calls'])) for k,r in rows.items()]
    result = [round(statistics.geometric_mean(ratios),4), sum(x>1 for x in ratios)]
    if len(rows) < 2:
        return result + ['', '']
    rng = random.Random(1729)
    samples = sorted(statistics.geometric_mean(rng.choices(ratios,k=len(rows))) for _ in range(10000))
    return result + [round(samples[i],4) for i in (250,9749)]


def report(paths):
    groups = {}
    for path in paths:
        with Path(path).open() as f:
            for row in csv.DictReader(f):
                if row['stage'] != 'measure':
                    continue
                micro = 'bytes' in row
                keys = ('bytes','segments','pattern','hits','source','clients','variant') if micro else (
                    'mode','layer','shape','clients','variant','enabled')
                key = tuple(row[k] for k in keys)
                forks = groups.setdefault(key,{})
                assert row['fork'] not in forks, key
                forks[row['fork']] = row
    assert groups
    writer = csv.writer(sys.stdout,lineterminator='\n')
    writer.writerow([*keys,'forks','rps','mean_ms','p50_ms','p95_ms','p99_ms',
                     *([] if micro else ['window_cpu_ms','hwm_mib']),'ratio','wins','low','high'])
    for key, rows in sorted(groups.items()):
        ref = None
        if micro and key[-1] != 'base':
            ref = groups[key[:-1]+('base',)]
        if not micro and key[0]=='enhanced' and key[-1]=='1':
            ref = groups[key[:-1]+('0',)]
        writer.writerow([*key,len(rows),*summary(list(rows.values())),*contrast(rows,ref)])


if __name__ == '__main__':
    report(sys.argv[1:])
