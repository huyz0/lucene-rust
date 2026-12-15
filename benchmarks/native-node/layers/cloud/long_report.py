"""Long wire confirmation. Resample paired windows within each JVM."""
import csv
import random
import statistics
import sys

groups = {}
for path in sys.argv[1:]:
    with open(path) as f:
        for row in csv.DictReader(f):
            if row['stage'] != 'measure' or row['shape'] != 'page':
                continue
            assert row['layer'] == 'https' and row['clients'] == '32'
            assert int(row['elapsed_ns']) >= 120_000_000_000
            assert int(row['batched']) == int(row['fetch'])
            pairs = groups.setdefault(row['fork'], {})
            arms = pairs.setdefault(row['pair'], {})
            assert row['enabled'] not in arms
            n = int(row['calls'])
            arms[row['enabled']] = {
                'rps': n*1e9/int(row['elapsed_ns']),
                'mean_ms': int(row['sum_ns'])/n/1e6,
                'p50_ms': int(row['p50_ns'])/1e6,
                'p95_ms': int(row['p95_ns'])/1e6,
                'p99_ms': int(row['p99_ns'])/1e6,
                'cpu_ms': int(row['cpu_ns'])/int(row['all_calls'])/1e6,
                'hwm_mib': int(row['hwm_kib'])/1024,
            }

assert len(groups) == 2 and all(len(pairs) == 5 for pairs in groups.values())
ordered = [pair for pairs in groups.values() for pair in pairs.values()]
assert sum(next(iter(p)) == '1' for p in ordered) == 5
writer = csv.writer(sys.stdout, lineterminator='\n')
writer.writerow(['metric','java_median','native_median','ratio','low','high','native_higher'])
for key in ordered[0]['1']:
    medians = [statistics.median(pair[arm][key] for pair in ordered) for arm in ('0','1')]
    ratios = [[p['1'][key]/p['0'][key] for p in pairs.values()] for pairs in groups.values()]
    rng = random.Random(79)
    samples = sorted(statistics.geometric_mean(x for fork in ratios for x in rng.choices(fork, k=5))
                     for _ in range(10000))
    values = sum(ratios, [])
    metrics = [*medians, statistics.geometric_mean(values), samples[250], samples[9749]]
    writer.writerow([key, *(round(x,4) for x in metrics), sum(x > 1 for x in values)])
