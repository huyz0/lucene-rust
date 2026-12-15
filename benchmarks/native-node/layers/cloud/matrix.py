"""Stratified microbenchmark screen. Use --full for the Cartesian product."""
import argparse
import csv
import itertools
from pathlib import Path
import random
import subprocess

from screen import FLAGS, options
from layers import CLASSPATH, FIELDS


def cells(full):
    axes = [(256, 1024, 4096, 16384, 65536), (1, 8, 32), ('sequential','clustered','scattered'),
            (1,10,100,1000), ('full','id'), (1,8,32,64)]
    if full:
        return list(itertools.product(*axes))
    return [
        (1024, 1, 'sequential', 100, 'full', 1),
        (256, 8, 'scattered', 1000, 'id', 8),
        (4096, 32, 'clustered', 100, 'full', 32),
        (16384, 1, 'scattered', 10, 'id', 64),
        (65536, 8, 'sequential', 10, 'full', 1),
        (1024, 1, 'sequential', 1, 'full', 8),
        (1024, 1, 'sequential', 100, 'id', 1)]


def run():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--full', action='store_true')
    cli.add_argument('--grid', action='store_true', help='100 consecutive 1 KiB documents at one client')
    cli.add_argument('--variants', nargs='+', choices=FLAGS, default=['base','heap','combined'])
    cli.add_argument('--ms', type=int, default=1000)
    cli.add_argument('--forks', type=int, default=2)
    cli.add_argument('--out', required=True)
    args = cli.parse_args()
    java = ['java','--enable-native-access=ALL-UNNAMED','--add-modules=jdk.incubator.vector',
            '-XX:ActiveProcessorCount=6','-Xms1g','-Xmx1g','-cp',CLASSPATH]
    main = ['org.lucenerust.opensearch.FetchMatrix','matrix']
    if not Path('matrix').exists():
        subprocess.run(java + main + ['create'], check=True)
    rng = random.Random(97261)
    rng.shuffle(args.variants)
    with open(args.out, 'x') as out:
        writer = csv.writer(out, lineterminator='\n')
        writer.writerow(['fork','variant','bytes','segments','pattern','hits','source','clients','stage', *FIELDS[6:14]])
        for fork in range(args.forks):
            order = [cells(False)[0]] if args.grid else cells(args.full)
            rng.shuffle(order)
            for variant in args.variants:
                with subprocess.Popen(java + options(variant).split() + main + ['run'], text=True,
                                      stdin=subprocess.PIPE, stdout=subprocess.PIPE) as p:
                    for i, cell in enumerate([cells(False)[0], *order]):
                        stage = 'warm' if i == 0 else 'measure'
                        p.stdin.write(' '.join(map(str, (*cell, args.ms))) + '\n')
                        p.stdin.flush()
                        for line in p.stdout:
                            if line.startswith('ROW '):
                                writer.writerow([fork,variant,*cell,stage,*line.strip()[4:].split(',')])
                                out.flush()
                                break
                        else:
                            raise RuntimeError((cell, variant))
                    p.stdin.close()
                    assert p.wait() == 0
            args.variants.reverse()


if __name__ == '__main__':
    run()
