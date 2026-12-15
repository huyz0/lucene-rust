"""Isolate Security policies on one immutable distributed index in disposable sbx."""
import base64
import json
import os
from pathlib import Path
import subprocess
import sys

import cluster_pressure as cp

POLICIES = ('read', 'dls', 'fls', 'mask', 'all')
policy = 'all'
tag = os.environ['TRIAL']


def roles():
    api = '/_plugins/_security/api/'
    for key in POLICIES:
        user = 'pressure_' + key
        permission = dict(index_patterns=[cp.INDEX], allowed_actions=['read'])
        if key in ('dls', 'all'):
            permission['dls'] = json.dumps({'range': {'n': {'lt': cp.VISIBLE}}})
        if key in ('fls', 'all'):
            permission['fls'] = ['~secret']
        if key in ('mask', 'all'):
            permission['masked_fields'] = ['private_id']
        cp.call(api + 'roles/' + user, dict(cluster_permissions=['cluster_composite_ops_ro'],
                                           index_permissions=[permission]), method='PUT')
        cp.call(api + 'internalusers/' + user, dict(password=os.environ['PRESSURE_READER_PASSWORD']), method='PUT')
        cp.call(api + 'rolesmapping/' + user, dict(users=[user]), method='PUT')


def select(key):
    global policy
    policy = key
    login = 'pressure_' + key + ':' + os.environ['PRESSURE_READER_PASSWORD']
    cp.AUTH['pressure_reader'] = 'Basic ' + base64.b64encode(login.encode()).decode()


def check(data, body):
    assert data['_shards']['successful'] == 4 and not data['timed_out']
    restricted = policy in ('dls', 'all')
    total = cp.VISIBLE if restricted else cp.N
    if body == cp.FAST:
        total = cp.RESTRICTED if restricted else cp.EXPECTED
    assert data['hits']['total'] == dict(value=total, relation='eq')
    if body == cp.HEAVY:
        buckets = data['aggregations']['keys']['buckets']
        assert len(buckets) == 30000 and all(b['key'] == i and b['doc_count'] == 1 for i,b in enumerate(buckets))
    if body == cp.SLOW:
        hits = data['hits']['hits']
        assert len(hits) == 256
        for i, hit in enumerate(hits):
            src = hit['_source']
            assert hit['_id'] == str(i) and src['n'] == i and src['price'] == i * 7919 % cp.N
            assert src['tag'] == ('a' if i % 7 == 0 else 'b') and src['payload'] == '%08d' % i + 'x'*1016
            if policy in ('fls', 'all'):
                assert 'secret' not in src
            else:
                assert src['secret'] == 'hidden'
            if policy in ('mask', 'all'):
                assert src['private_id'] and 'plain-' not in src['private_id']
            else:
                assert src['private_id'] == 'plain-' + str(i)


def record(nodes, name, start):
    for i, proc in nodes.items():
        command = ['jdk/bin/jcmd', str(proc.pid)]
        if start:
            command += ['JFR.start', 'name=search', 'settings=profile', 'maxsize=64m']
        else:
            command += ['JFR.stop', 'name=search', 'filename=' + str(Path(f'{name}-{i}.jfr').resolve())]
        subprocess.run(command, check=True)


def measure(nodes, phase):
    expected = 'unpooled' if 'forced' in tag else 'opensearch_configured'
    for i in nodes:
        lines = (Path(sys.argv[2])/str(i)/'stdout').read_text().splitlines()
        line = next(l for l in lines if 'creating NettyAllocator' in l)
        assert 'name=' + expected in line, line
        print(line)
    profile = 'profile' in tag
    alloc = phase == 'alloc'
    rate = int(os.getenv('TARGET_RPS', '0'))
    assert rate >= 0 and not (rate and (profile or alloc))
    policies = os.getenv('POLICIES', ','.join(POLICIES)).split(',')
    for key in policies:
        select(key)
        for body in (cp.FAST, cp.SLOW):
            cp.mode(False)
            java = cp.call(cp.SEARCH, body)
            check(java, body)
            cp.mode(True)
            native = cp.call(cp.SEARCH, body)
            check(native, body)
            assert native['hits'] == java['hits'], key
    with Path(tag+'-'+phase+'.jsonl').open('w') as out:
        for rep in range(1 if alloc or profile else 2):
            for key in policies[::1 if not rep else -1]:
                select(key)
                name = tag + '-' + key
                if profile:
                    record(nodes, name, True)
                cases = [(cp.FAST, False), (cp.SLOW, False), (cp.SLOW, True)]
                if rate:
                    cases = [(cp.SLOW, True)]
                if profile:
                    cases = [(cp.SLOW, False)]
                for body, paced in cases:
                    order = ['java', 'native']
                    if (POLICIES.index(key) + rep + int(paced)) % 2:
                        order.reverse()
                    if profile:
                        order = ['native']
                    for engine in order:
                        cp.mode(engine == 'native')
                        calls = 1024 if profile else (128 if alloc else 256)
                        if rate:
                            calls = 2048
                        row = cp.measure_case(nodes, engine, body, 32 if profile else 64, calls, phase,
                                              paced=paced, rate=rate)
                        row.update(policy=key, target_rps=rate, variant=tag, rep=rep, paced=paced,
                                   fallback_rate=1-row['accelerated']/(4*calls) if engine=='native' else None)
                        print(json.dumps(row), file=out, flush=True)
                        print(name, rep, engine, row['shape'], paced, round(row.get('rps',0),1), flush=True)
                if profile:
                    record(nodes, name, False)
    cp.wait(lambda: list(cp.resources([0,1,2]).values()) == [[0,0,0]]*3, timeout=20)


if __name__ == '__main__':
    if '--security' not in sys.argv or '--engine' not in sys.argv or sys.argv[3] not in ('setup','bench','alloc'):
        sys.exit('use HOME DATA setup|bench|alloc --security --engine')
    security = cp.security

    def configure(home, phase):
        security(home, phase)
        select('all')

    cp.security = configure
    cp.restricted_role = roles
    cp.check = check
    cp.measure = measure
    cp.JVM_OPTIONS = ['-Xms1280m', '-Xmx1280m']
    if 'forced' in tag:
        cp.JVM_OPTIONS.append('-Dopensearch.use_unpooled_allocator=true')
    cp.main()
