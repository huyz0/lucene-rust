"""Verify the two plugin jars on the same stopped standard-engine fixture."""
import argparse
import os
from pathlib import Path
import secrets
import shutil

from fixture import cp
from layers import stats, launch, invoke
from ml_access import client
from standard_fetch import exercise


def check(source, native):
    jar, = Path('repo-sec/plugins/accelerated-search').glob('lucene-rust-*.jar')
    shutil.copyfile(source, jar)
    with launch('enhanced') as (_, runner):
        for layer in ['node', 'https', 'grpc']:
            before = stats('enhanced')
            values = invoke(layer, 'page', 8, 500, runner).split(',')
            q, f, e = [b-a for a, b in zip(before, stats('enhanced'))]
            print('routing', source.name, layer, q, f, e, flush=True)
            assert q == int(values[7]) and f == (q*100 if native else 0) and e == 0
        pwd = 'Aa7!' + secrets.token_hex(24)
        exercise(client(cp.TLS, os.environ['PRESSURE_ADMIN_PASSWORD'], cp.BASE),
                 client(cp.TLS, pwd, cp.BASE), pwd, native)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--baseline', type=Path, required=True)
    parser.add_argument('--candidate', type=Path, required=True)
    args = parser.parse_args()
    check(args.baseline, False)
    check(args.candidate, True)
