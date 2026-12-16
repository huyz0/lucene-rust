"""Secured same-index comparisons against stock and the prior plugin."""
import argparse
import csv
import json
import os
from contextlib import chdir
from pathlib import Path
import random
import shutil

import layers
from fixture import cp
import screen


def snapshot(pid):
    # The agent publishes all snapshots in the launch directory.
    with chdir(layers.ROOT):
        return screen.snapshot(pid)

FLAGS = ['visitor','hit','query','ids','owned']
ARMS = ['stock','before',*FLAGS,'all']


def install(arm):
    if arm == 'stock':
        return 'stock'
    jar = 'final' if arm == 'compat' else 'plugin' if arm in FLAGS or arm == 'all' else arm
    shutil.copyfile(jar+'.jar', 'repo-sec/plugins/accelerated-search/lucene-rust-0.1.0.jar')
    shutil.copyfile('original.so' if arm in ('before','encoding','selected','compat') else 'lazy.so', 'base32.so')
    return 'enhanced'


def options(arm):
    features = ['ids'] if arm == 'adaptive' else FLAGS if arm == 'all' else [arm] if arm in FLAGS else []
    return ' '.join('-Dspike.'+x+'=true' for x in features)


def invoke(shape, clients, ms):
    extra = {'page':'page=true', 'ids':'page=true&ids=true', 'count':'page=false',
             'total':'page=false&total=true'}[shape]
    con = cp.connection()
    try:
        con.request('POST', f'/_plugins/layer_bench?clients={clients}&ms={ms}&{extra}', b'',
                    {'Authorization':cp.AUTH['pressure_reader']})
        response = con.getresponse()
        data = response.read()
        assert response.status == 200, data[:500]
        return json.loads(data)['row']
    finally:
        con.close()


def read_stats(mode):
    if mode == 'stock':
        return (0,0,0,0)
    data = cp.call('/_plugins/accelerated/stats')
    assert data['off_heap_memory']['query_cache']['limit_in_bytes'] == 0
    return tuple(data[k] for k in ('accelerated_queries','accelerated_fetches','accelerated_errors',
                                  'accelerated_batched_fetches'))


def throttle():
    return int(dict(line.split() for line in Path('/sys/fs/cgroup/cpu.stat').read_text().splitlines())['throttled_usec'])


def run(args, arm, fork):
    mode = install(arm)
    target = args.out / f'{fork}-{arm}.csv'
    assert not target.exists()
    os.environ['LAYER_JVM'] = options(arm)
    if args.profile:
        os.environ['LAYER_JVM'] += ' ' + Path('profile/opts32').read_text().strip()
    with layers.launch(mode) as (node, runner), target.with_suffix('.tmp').open('w') as f:
        if args.large:
            hits = cp.call('/counts-pressure/_search?request_cache=false', {'size':100})['hits']['hits']
            assert len(hits) == 100 and all(len(h['_source']['payload']) == 16384 for h in hits)
        out = csv.writer(f, lineterminator='\n')
        out.writerow(layers.FIELDS+['arm','batched','throttle_us','hwm_kib','rep'])

        def one(shape, route, clients, ms, rep):
            hit = shape in ('page','ids')
            before = read_stats(mode)
            probe = args.profile and rep
            if probe:
                start = snapshot(node.pid)
            delay, cpu = throttle(), layers.ticks(node)
            line = invoke(shape, clients, ms) if route == 'node' else layers.invoke(route, shape, clients, ms, runner)
            cpu, delay = layers.ticks(node)-cpu, throttle()-delay
            row = list(map(int, line.split(',')))
            if probe:
                stop = snapshot(node.pid)
                phases = {k:[b-a for a,b in zip(start[k],v)] for k,v in stop.items()}
                with target.with_suffix('.jsonl').open('a') as log:
                    print(json.dumps(dict(fork=fork,arm=arm,shape=shape,route=route,clients=clients,
                                          requests=row[7],phases=phases)),file=log)
            q,fetch,errors,batch = [b-a for a,b in zip(before,read_stats(mode))]
            assert row[0] >= clients and row[1] >= ms*1000000
            assert q == (0 if mode == 'stock' else row[7]) and not errors, (q,row,errors)
            assert fetch == q*100*hit and batch <= fetch, (batch,fetch,q)
            if args.large and fetch:
                # Three 16 KiB documents per 64 KiB batch leave a final singleton.
                expected = 100 if arm in ('final','adaptive','ids','all') else 99
                assert batch == expected*q, (arm,batch,q)
            else:
                assert batch == fetch
            peak = next(x.split()[1] for x in Path(f'/proc/{node.pid}/status').read_text().splitlines()
                        if x.startswith('VmHWM:'))
            stage = 'measure' if rep else 'warm'
            out.writerow([fork,mode,route,shape,clients,stage,*row,q,fetch,cpu,layers.rss(node),
                          arm,batch,delay,peak,rep])
            f.flush()
            print(target,stage,route,shape,rep,round(row[0]*1e9/row[1]),flush=True)

        cells = [(shape,'node') for shape in ['page','ids','total','count']]
        if args.large or args.ids_only:
            cells = [('ids','node'), ('total','node')]
        cells += [('page',route) for route in args.wire]
        for shape,route in cells:
            one(shape,route,args.clients,args.warm,0)
        random.Random(373+fork).shuffle(cells)
        for rep in range(1,args.reps+1):
            for shape,route in cells:
                one(shape,route,args.clients,args.ms,rep)
            cells.reverse()
    target.with_suffix('.tmp').rename(target)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--out', required=True, type=Path)
    cli.add_argument('--arms', nargs='+', default=ARMS,choices=ARMS+['selected','adaptive','encoding','final'])
    cli.add_argument('--forks',type=int,default=2)
    cli.add_argument('--reps',type=int,default=2)
    cli.add_argument('--warm',type=int,default=9000)
    cli.add_argument('--ms',type=int,default=5000)
    cli.add_argument('--clients',type=int,default=32)
    cli.add_argument('--ids-only',action='store_true')
    cli.add_argument('--large',action='store_true')
    cli.add_argument('--profile',action='store_true')
    cli.add_argument('--wire',nargs='*',choices=['https','grpc'],default=[])
    args = cli.parse_args()
    if args.large:
        assert not args.wire
        import fixture
        args.out = args.out.resolve()
        root = fixture.ROOT / 'large'
        root.mkdir(exist_ok=True)
        for name in ['profile','stock-sec','repo-sec','runner','node34','modules','lib','original.so','lazy.so','plugin.jar','before.jar','encoding.jar','selected.jar','adaptive.jar','final.jar']:
            if (fixture.ROOT / name).exists() and not os.path.lexists(root / name):
                (root / name).symlink_to(fixture.ROOT / name)
        os.chdir(root)
        fixture.ROOT = root
        layers.SEED = fixture.SEED = root / 'fixture'
        layers.ACTIVE = fixture.ACTIVE = root / 'trial-data'
        if not fixture.SEED.exists():
            fixture.setup(page_bytes=16384)
    args.out.mkdir(exist_ok=True)
    random.Random(3654).shuffle(args.arms)
    for fork in range(1,args.forks+1):
        for arm in args.arms:
            run(args,arm,fork)
        args.arms.reverse()
