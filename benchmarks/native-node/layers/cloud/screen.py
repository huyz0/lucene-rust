"""Closed-loop screens over a single sealed fixture. Run from /tmp/hot."""
import argparse
import csv
import itertools
import json
import os
from pathlib import Path
import random
import subprocess
import time

import layers
from fixture import cp
from paired_fetch import select

layers.LOCAL.add('sequential')
layers.ALL.append('sequential')

FLAGS = {
    'early': 'earlyOnly', 'base': '', 'lazy': 'lazy', 'compact': 'compact', 'block': 'block', 'hint': 'noHint',
    'plan': 'plan', 'direct': 'direct', 'view': 'direct view',
    'adaptive': 'adapt docs=256 kib=512',
    'combined': 'compact block noHint plan adapt docs=256 kib=512 lazy direct view',
    'heap': 'compact block noHint plan adapt docs=256 kib=512 lazy',
}
for docs, kib in itertools.product((32, 64, 128, 256), (64, 128, 256, 512)):
    FLAGS[f'd{docs}k{kib}'] = f'docs={docs} kib={kib}'


def options(name):
    return ' '.join('-Dfetch.' + (x if '=' in x else x + '=true') for x in FLAGS[name].split())


def snapshot(pid):
    base = Path(f'snapshot-{pid}')
    req = base.with_suffix('.request')
    req.touch()
    for _ in range(1000):
        if not req.exists():
            with base.with_suffix('.csv').open() as f:
                return {k: list(map(int, values)) for k, *values in csv.reader(f)}
        time.sleep(.01)
    raise TimeoutError(pid)


def counters():
    stats = cp.call('/_plugins/accelerated/stats')
    return {k: v for k, v in stats.items() if k.startswith('fetch_') and isinstance(v, int)}


def run(args, fork, mode, variant):
    rng = random.Random(1187 + fork)
    local = mode in layers.LOCAL
    native = mode in layers.NATIVE
    routes = ['ffm' if mode == 'ffm' else 'core'] if local else args.routes
    jvm = options(variant)
    if args.profile:
        assert native
        jvm += ' -Dfetch.profile=true ' + Path('profile/opts32').read_text().strip()
        jvm += ' -XX:NativeMemoryTracking=summary'
    os.environ['LAYER_JVM'] = jvm
    if local:
        os.environ['JDK_JAVA_OPTIONS'] = jvm
    else:
        os.environ.pop('JDK_JAVA_OPTIONS', None)
    target = Path(args.out, f'{fork}-{mode}-{variant}.csv')
    target.parent.mkdir(parents=True, exist_ok=True)
    assert not target.exists(), target
    with layers.launch(mode) as (node, runner), target.with_suffix('.tmp').open('w') as f:
        p = node or runner
        writer = csv.writer(f, lineterminator='\n')
        writer.writerow(layers.FIELDS + ['variant', 'enabled', 'hwm_kib', 'throttled_us'])
        current = None

        def throttle():
            return int(dict(line.split() for line in Path('/sys/fs/cgroup/cpu.stat').read_text().splitlines())['throttled_usec'])

        def one(route, shape, n, enabled, stage, ms):
            nonlocal current
            if native and current != enabled:
                select(enabled)
                current = enabled
            before = layers.stats(mode)
            if args.profile and stage == 'measure':
                stats, phases = counters(), snapshot(p.pid)
            cpu, delay = layers.ticks(p), throttle()
            values = list(map(int, layers.invoke(route, shape, n, ms, runner).split(',')))
            cpu, delay = layers.ticks(p) - cpu, throttle() - delay
            if mode == 'engine':
                values.append(-1)
            q, fetch, errors = [v-u for u, v in zip(before, layers.stats(mode))]
            assert len(values) == 8 and values[0] >= n and values[1] >= ms*1000000 and not errors
            if native:
                assert q == values[7] and fetch == (q*100 if enabled and shape == 'page' else 0), (q, fetch, values)
            if args.profile and stage == 'measure':
                end = snapshot(p.pid)
                delta = {k: [b-a for a,b in zip(phases[k],v)] for k,v in end.items()}
                record = dict(route=route, shape=shape, clients=n, enabled=enabled, queries=q, phases=delta,
                              batch={k:v-stats[k] for k,v in counters().items()})
                with target.with_suffix('.jsonl').open('a') as log:
                    print(json.dumps(record), file=log)
            hwm = next(line.split()[1] for line in Path(f'/proc/{p.pid}/status').read_text().splitlines()
                       if line.startswith('VmHWM:'))
            writer.writerow([fork, mode, route, shape, n, stage, *values, q, fetch, cpu, layers.rss(p),
                             variant, int(enabled), hwm, delay])
            f.flush()
            print(target, route, shape, n, stage, enabled, round(1e9*values[0]/values[1]), flush=True)

        arms = [False, True] if native else [mode == 'ffm']
        warm = list(itertools.product(routes, arms))
        rng.shuffle(warm)
        for route, enabled in warm:
            one(route, 'page', 8, enabled, 'warm', args.warm)
        if args.profile:
            subprocess.run(['jcmd', str(p.pid), 'JFR.start', 'settings=profile', 'name=fetch'], check=True)
        cells = list(itertools.product(routes, args.clients))
        rng.shuffle(cells)
        for i, (route, n) in enumerate(cells + [(r, 8) for r in routes]):
            shape = 'page' if i < len(cells) else 'count'
            reverse = (fork + routes.index(route) + args.clients.index(n)) % 2 if shape == 'page' else fork % 2
            for enabled in arms[::-1] if reverse else arms:
                one(route, shape, n, enabled, 'measure', args.ms)
        if args.profile:
            subprocess.run(['jcmd', str(p.pid), 'JFR.stop', 'name=fetch', f'filename={target.absolute()}.jfr'], check=True)
            with target.with_suffix('.nmt').open('w') as log:
                subprocess.run(['jcmd', str(p.pid), 'VM.native_memory', 'summary'], stdout=log, check=True)
    target.with_suffix('.tmp').rename(target)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--out', required=True)
    cli.add_argument('--modes', nargs='+', default=['enhanced'], choices=sorted(set(layers.ALL) - {'standard'}))
    cli.add_argument('--variants', nargs='+', default=['base'], choices=FLAGS)
    cli.add_argument('--routes', nargs='+', default=['node','https','grpc'])
    cli.add_argument('--clients', type=int, nargs='+', default=[1,8,32,64])
    cli.add_argument('--ms', type=int, default=4000)
    cli.add_argument('--warm', type=int, default=10000)
    cli.add_argument('--forks', type=int, default=2)
    cli.add_argument('--profile', action='store_true')
    args = cli.parse_args()
    order = list(itertools.product(args.modes, args.variants))
    random.Random(4815).shuffle(order)
    for fork in range(1, args.forks+1):
        for mode, variant in order:
            run(args, fork, mode, variant)
        order.reverse()
