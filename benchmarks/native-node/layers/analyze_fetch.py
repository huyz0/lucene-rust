"""Compare only same-fork pairs. RPS is per elapsed window and tails are batch statistics."""
from pathlib import Path
import csv
import math
import statistics
import sys


def summarize(root):
    groups = {}
    for fork in range(1, 5):
        with (root / f'fetch-{fork}.csv').open() as f:
            for r in csv.DictReader(f):
                assert int(r['fork']) == fork
                key = r['layer'], r['shape'], int(r['clients'])
                q = int(r['query'])
                assert q == int(r['all_calls']) >= int(r['calls'])
                assert int(r['fetch']) == (100*q if r['mode'] == 'native' and r['shape'] == 'page' else 0)
                if r['stage'] != 'measure':
                    continue
                pair = groups.setdefault(key, {}).setdefault(fork, {})
                assert r['mode'] not in pair
                pair[r['mode']] = (1e9*int(r['calls']) / int(r['elapsed_ns']),
                                   int(r['sum_ns']) / int(r['calls']) / 1e6,
                                   int(r['p95_ns']) / 1e6, int(r['p99_ns']) / 1e6,
                                   int(r['cpu_ns']) / q / 1e6)
    assert len(groups) == 15
    w = csv.writer(sys.stdout, lineterminator='\n')
    metrics = ['rps', 'mean_ms', 'p95_ms', 'p99_ms', 'window_cpu_ms']
    w.writerow(['layer', 'shape', 'clients', 'ratio', 'wins',
                *(mode+'_'+m for m in metrics for mode in ('java', 'native'))])
    for key, pairs in sorted(groups.items()):
        assert len(pairs) == 4
        ratios = [p['native'][0]/p['java'][0] for p in pairs.values()]
        medians = [statistics.median(p[mode][i] for p in pairs.values())
                   for i in range(len(metrics)) for mode in ('java', 'native')]
        w.writerow([*key, round(math.exp(statistics.mean(map(math.log, ratios))), 4),
                    sum(v > 1 for v in ratios), *[round(v, 3) for v in medians]])


if __name__ == '__main__':
    summarize(Path(sys.argv[1] if len(sys.argv) > 1 else 'secured-fetch'))
