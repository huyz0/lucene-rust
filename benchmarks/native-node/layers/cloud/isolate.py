"""Measure plugin presence separately from query and fetch routing on a single secured shard."""
import argparse
import csv
from pathlib import Path
import random

from fixture import cp
import layers


def run(out, mode, fork, ms):
    target = out / f'{fork}-{mode}.csv'
    assert not target.exists()
    plugin = mode == 'enhanced'
    arms = ['00', '10', '11', '01'] if plugin else ['00'] * 4
    random.Random(4187).shuffle(arms)
    if fork % 2 == 0:
        arms.reverse()
    with layers.launch(mode) as (node, runner), target.with_suffix('.tmp').open('w') as f:
        writer = csv.writer(f, lineterminator='\n')
        writer.writerow(layers.FIELDS + ['arm', 'round', 'batched', 'hwm_kib', 'throttled_us'])

        def snapshot():
            batch = cp.call('/_plugins/accelerated/stats').get('accelerated_batched_fetches') if plugin else None
            throttle = dict(line.split() for line in Path('/sys/fs/cgroup/cpu.stat').read_text().splitlines())
            return layers.stats(mode), batch, int(throttle['throttled_usec']), layers.ticks(node)

        def sample(arm, shape, stage, rep, millis):
            query, fetch = map(int, arm)
            if plugin:
                cp.call('/counts-pressure/_settings', {'index.search.accelerated': bool(query),
                                                       'index.fetch.accelerated': bool(fetch)}, method='PUT')
            old, before, delay, start = snapshot()
            row = list(map(int, layers.invoke('node', shape, 64, millis, runner).split(',')))
            new, after, throttle, end = snapshot()
            q, reads, errors = [y-x for x,y in zip(old, new)]
            replayed = None if before is None else after-before
            peak = next(line.split()[1] for line in Path(f'/proc/{node.pid}/status').read_text().splitlines()
                        if line.startswith('VmHWM:'))
            writer.writerow([fork,mode,'node',shape,64,stage,*row,q,reads,end-start,layers.rss(node),
                             arm,rep,replayed,peak,throttle-delay])
            f.flush()
            print(target, shape, stage, arm, round(row[0]*1e9/row[1]), q, reads, replayed, flush=True)
            assert row[0] >= 64 and row[1] >= millis*1000000 and not errors
            assert q == query*row[7] and reads == fetch*row[7]*100*(shape == 'page')
            assert replayed is None or replayed == reads

        for arm in arms:
            sample(arm, 'page', 'warm', 0, 15000)
        for rep, order in enumerate([arms, arms[::-1]], 1):
            for arm in order:
                sample(arm, 'page', 'measure', rep, ms)
        for arm in arms:
            sample(arm, 'count', 'measure', 1, 5000)
    target.with_suffix('.tmp').rename(target)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--out', type=Path, required=True)
    cli.add_argument('--ms', type=int, default=10000)
    cli.add_argument('--forks', type=int, default=2)
    args = cli.parse_args()
    args.out.mkdir(exist_ok=True)
    modes = ['enhanced','stock']
    for fork in range(1, args.forks+1):
        for mode in modes:
            run(args.out, mode, fork, args.ms)
        modes.reverse()
