"""Counterbalanced warm within-node fetch comparisons with a count control."""
import argparse
import csv
import os
from pathlib import Path
import random

import layers
from paired_fetch import select
from screen import options
from fixture import cp


def batched():
    return cp.call('/_plugins/accelerated/stats').get('accelerated_batched_fetches')


def run(args, variant, fork):
    os.environ['LAYER_JVM'] = options(variant)
    target = Path(args.out, f'{fork}-{variant}.csv')
    target.parent.mkdir(exist_ok=True)
    assert not target.exists()
    rng = random.Random(173+fork)
    with layers.launch('enhanced') as (node, runner), target.with_suffix('.tmp').open('w') as out:
        writer = csv.writer(out, lineterminator='\n')
        writer.writerow(layers.FIELDS + ['variant','enabled','hwm_kib','throttled_us','pair','batched'])

        def sample(enabled, stage, ms, pair, shape='page'):
            select(enabled)
            before = layers.stats('enhanced')
            frames = batched()

            def delay():
                return int(dict(line.split() for line in Path('/sys/fs/cgroup/cpu.stat').read_text().splitlines())['throttled_usec'])
            cpu, throttle = layers.ticks(node), delay()
            values = list(map(int, layers.invoke(args.route,shape,args.clients,ms,runner).split(',')))
            cpu, throttle = layers.ticks(node)-cpu, delay()-throttle
            q,f,e = [b-a for a,b in zip(before,layers.stats('enhanced'))]
            if frames is not None:
                frames = batched() - frames
                assert frames == f, (frames, f)
            assert q == values[7] and not e and f == (q*100 if enabled and shape == 'page' else 0)
            assert values[0] >= args.clients and values[1] >= ms*1000000
            peak = next(line.split()[1] for line in Path(f'/proc/{node.pid}/status').read_text().splitlines()
                        if line.startswith('VmHWM:'))
            writer.writerow([fork,'enhanced',args.route,shape,args.clients,stage,*values,q,f,cpu,layers.rss(node),
                             variant,int(enabled),peak,throttle,pair,frames])
            out.flush()
            print(target, pair, shape, stage, enabled, round(1e9*values[0]/values[1]), flush=True)

        for enabled in [True,False,False,True]:
            sample(enabled,'warm',args.warm//4,0)
        order = [True,False]*(args.pairs//2)
        if args.pairs % 2:
            order.append(fork % 2 == 1)
        rng.shuffle(order)
        for i, first in enumerate(order,1):
            for enabled in (first,not first):
                sample(enabled,'measure',args.ms,i)
        for enabled in (first,not first):
            sample(enabled,'measure',min(args.ms,5000),1,'count')
    target.with_suffix('.tmp').rename(target)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--out',required=True)
    cli.add_argument('--variants',nargs='+',default=['early','base','combined'])
    cli.add_argument('--route',choices=['node','https','grpc'],default='https')
    cli.add_argument('--clients',type=int,default=32)
    cli.add_argument('--pairs',type=int,default=6)
    cli.add_argument('--forks',type=int,default=1)
    cli.add_argument('--warm',type=int,default=40000)
    cli.add_argument('--ms',type=int,default=15000)
    args=cli.parse_args()
    assert args.pairs >= 2 and args.forks >= 1 and (args.pairs * args.forks) % 2 == 0
    assert 0 < args.ms <= 120000 and 0 < args.warm <= 60000
    assert args.route != 'node' or args.ms <= 15000
    random.Random(1167).shuffle(args.variants)
    for fork in range(1,args.forks+1):
        for variant in args.variants:
            run(args,variant,fork)
        args.variants.reverse()
