"""Secured four-shard standard engine on an isolated, disposable loopback cluster."""
from pathlib import Path
import json
import socket
import sys

import cluster_pressure as cp
from screen import options


def partial():
    bad = '/fetch-unmapped'
    cp.call(bad, dict(settings=dict(number_of_shards=1,number_of_replicas=1)), method='PUT')
    try:
        cp.call(bad+'/_doc?refresh=true', {'other':1}, method='POST')
        path = '/counts-pressure,fetch-unmapped/_search?request_cache=false&allow_partial_search_results='
        response = cp.call(path+'true',cp.SLOW)
        assert response['_shards']['failed'] == 1 and response['_shards']['successful'] == 4
        assert [hit['_source']['n'] for hit in response['hits']['hits']] == list(range(256))
        strict = cp.call(path+'false',cp.SLOW,accept_error=True)
        assert strict['error']['type'] == 'search_phase_execution_exception'
        print('partial and strict failure checks passed', flush=True)
    finally:
        cp.call(bad, method='DELETE')


def run(name):
    home = Path('repo-sec').resolve()
    work = Path('cloud-' + name).resolve()
    work.mkdir(exist_ok=True)
    cp.security(home, 'bench')
    cp.TLS.check_hostname = True
    cp.JVM_OPTIONS = ['-Xms1280m', '-Xmx1280m', *options(name).split()]
    for i in range(3):
        with socket.socket() as s:
            s.bind(('127.0.0.1',cp.BASE+i))
    nodes = {}
    try:
        for i in range(3):
            nodes[i] = cp.start(home,work,i)
        cp.wait(cp.ready,180,1)
        assert cp.health()['cluster_name'] == work.name
        if not (work/'ready').exists():
            cp.setup()
            cp.restricted_role()
            (work/'ready').touch()
        cp.mode(True)
        for body in (cp.FAST,cp.SLOW,cp.HEAVY):
            cp.check(cp.call(cp.SEARCH,body),body)
        partial()
        for enabled in (False, True, True, False):
            cp.call('/'+cp.INDEX+'/_settings', {'index.fetch.accelerated':enabled}, method='PUT')
            sample = cp.measure_case(nodes,'native',cp.SLOW,8,64,'bench',fetch_enabled=enabled)
            sample.pop('latency_ms')
            sample['enabled'] = enabled
            print(json.dumps(sample),flush=True)
        cp.mode(True)
        cp.proof(home,work,nodes)
    finally:
        for p in nodes.values():
            if p.poll() is None:
                p.terminate()
        for p in nodes.values():
            try:
                p.wait(timeout=60)
            except cp.subprocess.TimeoutExpired:
                p.kill()
                p.wait()


if __name__ == '__main__':
    run(sys.argv[1])
