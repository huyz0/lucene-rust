"""Paired fetch toggles on the secured standard-engine fixture from layers.py."""
import csv
import itertools
import random
import sys

import layers as bench
from fixture import cp, verify, SEED


def select(enabled):
    cp.call('/counts-pressure/_settings', {'index.fetch.accelerated': enabled}, method='PUT')


def run(fork, confirm=False):
    verify(SEED)
    rng = random.Random(4137 + fork)
    with bench.launch('enhanced') as (node, runner), open(f'fetch-{fork}.csv', 'w', newline='') as output:
        w = csv.writer(output, lineterminator='\n')
        w.writerow(bench.FIELDS)
        current = None

        def sample(layer, shape, n, enabled, stage, ms):
            nonlocal current
            if current != enabled:
                select(enabled)
                current = enabled
            old = bench.stats('enhanced')
            cpu = bench.ticks(node)
            values = [int(x) for x in bench.invoke(layer, shape, n, ms, runner).split(',')]
            cpu = bench.ticks(node) - cpu
            q, f, errors = [v-u for u, v in zip(old, bench.stats('enhanced'))]
            assert values[0] >= n and values[1] >= ms * 1000000 and values[7] == q and errors == 0
            expected = q * 100 if enabled and shape == 'page' else 0
            assert f == expected, (layer, shape, n, enabled, f, expected)
            mode = 'native' if enabled else 'java'
            w.writerow([fork, mode, layer, shape, n, stage, *values, q, f, cpu, bench.rss(node)])
            output.flush()
            print(fork, mode, layer, shape, n, stage, round(values[0]*1e9/values[1]), f, flush=True)

        if confirm:
            for enabled in (True, False, False, True):
                sample('https', 'page', 32, enabled, 'warm', 10000)
            for first in (False, True, True, False, True, False):
                for enabled in (first, not first):
                    sample('https', 'page', 32, enabled, 'measure', 15000)
            return

        routes = ['node', 'https', 'grpc']
        warm = list(itertools.product(routes, [True, False]))
        for _ in range(2):
            rng.shuffle(warm)
            for layer, enabled in warm:
                sample(layer, 'page', 8, enabled, 'warm', 5000)

        cells = [(layer, 'page', n) for layer in routes for n in (1, 8, 32, 64)]
        cells += [(layer, 'count', 8) for layer in routes]
        rng.shuffle(cells)
        for layer, shape, n in cells:
            first = bool((routes.index(layer) + fork + (1, 8, 32, 64).index(n)) % 2)
            for enabled in (first, not first):
                sample(layer, shape, n, enabled, 'measure', 4000)


if __name__ == '__main__':
    if sys.argv[1:] == ['--confirm']:
        run(5, confirm=True)
    elif len(sys.argv) == 1:
        for fork in range(1, 5):
            run(fork)
    else:
        sys.exit('usage: paired_fetch.py [--confirm]')
