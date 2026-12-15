"""Exercise the staged enhanced jar with the security reader, one fresh node per variant."""
import os
import secrets
import sys

from fixture import cp
from layers import launch, invoke, stats
from ml_access import client
from screen import options, counters
from standard_fetch import exercise


def check(name):
    os.environ['LAYER_JVM'] = options(name) + ' -Dfetch.profile=true' if name != 'original' else ''
    with launch('enhanced') as (_, runner):
        for route in ('node', 'https', 'grpc'):
            old, before = stats('enhanced'), counters()
            result = invoke(route, 'page', 8, 500, runner).split(',')
            q, f, errors = [v-u for u, v in zip(old, stats('enhanced'))]
            assert q == int(result[7]) and f == 100*q and not errors
            values = {k:v-before[k] for k,v in counters().items()}
            if name != 'original':
                assert values['fetch_framesRead'] + values['fetch_singles'] == f
            print(name, route, q, f, errors, values, flush=True)
        password = 'Aa7!' + secrets.token_hex(24)
        exercise(client(cp.TLS, os.environ['PRESSURE_ADMIN_PASSWORD'], cp.BASE),
                 client(cp.TLS, password, cp.BASE), password, True)


if __name__ == '__main__':
    for variant in sys.argv[1:]:
        check(variant)
