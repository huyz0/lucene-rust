"""Run inside a disposable sbx after install.sh. Arguments match attribution/bench.py."""
import base64
import json
import os
import subprocess
import time
from pathlib import Path
import bench as b
from bench import cp

assert b.topology == 'sec' and __debug__
cp.TLS.check_hostname = True
direct = cp.connection
validate = b.verify
label = os.getenv('LABEL', b.variant)
relay = os.getenv('RELAY', '1') == '1'
grpc = 'secure-transport-grpc'
types = [grpc, 'secure-loopback'] if relay else [grpc]
extra = ['-Eaux.transport.types=' + ','.join(types), '-Eaux.transport.' + grpc + '.port=19741']
for name in types:
    for key, value in dict(enabled='true', pemcert_filepath='esnode.pem', pemkey_filepath='esnode-key.pem',
                           pemtrustedcas_filepath='root-ca.pem', clientauth_mode='OPTIONAL').items():
        extra.append(f'-Eplugins.security.ssl.aux.{name}.{key}={value}')


def connection(node=0):
    return direct(node) if node else direct(19640 - cp.BASE)


def deny():
    for auth, expected in [(None, 401), ('pressure_denied', 403)]:
        con = cp.connection()
        try:
            headers = {'Content-Type': 'application/json'}
            if auth:
                token = auth + ':' + os.environ['PRESSURE_READER_PASSWORD']
                headers['Authorization'] = 'Basic ' + base64.b64encode(token.encode()).decode()
            con.request('POST', cp.SEARCH, b'{}', headers)
            reply = con.getresponse()
            assert reply.status == expected, reply.status
            reply.read()
        finally:
            con.close()


def verify(data, body):
    if '_source' not in body:
        return validate(data, body)
    assert data['_shards']['successful'] == 4 and not data['timed_out']
    assert data['hits']['total'] == dict(value=cp.VISIBLE, relation='eq')
    assert len(data['hits']['hits']) == body['size']
    for i, hit in enumerate(data['hits']['hits']):
        assert hit['sort'] == [i] and hit['_id'] == str(i)
        if body['_source'] is False:
            assert '_source' not in hit
        else:
            s = hit['_source']
            assert set(s) == {'n', 'private_id'} and s['n'] == i
            assert s['private_id'] and 'plain-' not in s['private_id']


def protocols():
    for route in ([direct, connection] if relay else [direct]):
        cp.connection = route
        deny()
        verify(cp.call(cp.SEARCH, cp.SLOW), cp.SLOW)
    cp.connection = direct
    print('HTTPS verified', flush=True)
    subprocess.run(['java', '-XX:ActiveProcessorCount=2', '-cp', '.:lib/*', 'HttpCheck',
                    str(b.home/'config/root-ca.pem'), '19840', *(['19640'] if relay else [])], check=True)
    ports = ['19741', *(['19641'] if relay else [])]
    if os.getenv('REVERSE') == '1':
        ports.reverse()
    subprocess.run(['java', '-XX:ActiveProcessorCount=2', '--enable-native-access=ALL-UNNAMED',
                    '-cp', '.:lib/*:modules/transport-grpc/*', 'SecureSearch',
                    str(b.home/'config/root-ca.pem'), *ports], check=True)


def tx_bytes():
    stats = cp.call('/_nodes/stats/transport?filter_path=nodes.*.transport.tx_size_in_bytes')
    assert len(stats['nodes']) == 3
    return sum(n['transport']['tx_size_in_bytes'] for n in stats['nodes'].values())


def profile_page():
    cp.connection = direct
    paths = [str(Path(f'node-{i}.jfr').resolve()) for i in b.nodes]

    def record(i, start):
        args = ['jcmd', str(b.nodes[i].pid)]
        args += ['JFR.start', 'name=page', 'settings=profile'] if start else [
            'JFR.stop', 'name=page', 'filename='+paths[i]]
        subprocess.run(args, check=True, stdout=subprocess.DEVNULL)

    with b.ThreadPoolExecutor(3) as pool:
        list(pool.map(lambda i: record(i, True), b.nodes))
        try:
            b.case(cp.SLOW, 8, 512, False)
        finally:
            list(pool.map(lambda i: record(i, False), b.nodes))
    with Path(label+'-alloc.txt').open('w') as output:
        subprocess.run(['java', '-Xmx256m', 'Allocations', *paths], check=True, stdout=output)


def measure():
    b.verify = verify
    shapes = dict(count=cp.FAST, page=cp.SLOW, ids=dict(cp.SLOW, _source=False),
                  projected=dict(cp.SLOW, _source=['n', 'private_id']), paced=cp.SLOW)
    with Path(label+'.jsonl').open('w') as out:
        for clients in (1, 8):
            for name, body in shapes.items():
                routes = [direct]
                if relay and name in ('count','page','paced'):
                    routes = [direct, connection, connection, direct]
                for route in routes:
                    cp.connection = route
                    tx = tx_bytes()
                    row = b.case(body, clients, 128, name == 'paced')
                    # Include warmup and diagnostics for this counter only.
                    calls = row['calls'] + clients * max(2, 96//clients)
                    row['transport_tx_inclusive'] = (tx_bytes() - tx) / calls
                    row.update(shape=name, label=label, relay=route != direct)
                    print(json.dumps(row), file=out, flush=True)
                    print(label, clients, name, row['relay'], round(row['rps']), flush=True)


try:
    for i in range(3):
        options = [] if i else extra.copy()
        if os.getenv('COMPRESS') == '1':
            options.append('-Etransport.compress=true')
        b.nodes[i] = b.launch(i, options)
    cp.wait(b.ready, timeout=180, interval=.5)
    assert cp.health()['cluster_name'] == b.work.name
    if not (b.work/'built').exists():
        b.setup()
        (b.work/'built').touch()
    assert cp.call('/'+cp.INDEX+'/_count')['count'] == cp.N
    cp.call('/_plugins/_security/api/internalusers/pressure_denied',
            {'password': os.environ['PRESSURE_READER_PASSWORD']}, method='PUT')
    if not b.stock:
        cp.mode(True)
    protocols()
    measure()
    if os.getenv("JFR") == "1":
        profile_page()
finally:
    for p in b.nodes.values():
        if p.poll() is None:
            p.terminate()
    for p in b.nodes.values():
        try:
            p.wait(timeout=30)
        except subprocess.TimeoutExpired:
            p.kill()
            p.wait()
