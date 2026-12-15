"""Disposable three-process OpenSearch test. See cluster-pressure.md for setup."""
import argparse
import base64
import ssl
import concurrent.futures as futures
import http.client
import json
import math
import os
from pathlib import Path
import socket
import statistics
import subprocess
import threading
import time
import uuid

TLS = None
ENGINE = False
AUTH = {}
VISIBLE = 32768


def connection(node=0):
    if TLS:
        return http.client.HTTPSConnection('127.0.0.1', BASE + node, timeout=90, context=TLS)
    return http.client.HTTPConnection('127.0.0.1', BASE + node, timeout=90)


def security(home, phase):
    global TLS
    admin = os.environ['PRESSURE_ADMIN_PASSWORD']
    reader = os.environ['PRESSURE_READER_PASSWORD']
    assert admin and reader and admin != reader
    if phase == 'setup' and not (home / 'config/root-ca.pem').exists():
        from ml_access import configure
        TLS = configure(home, admin)
    else:
        TLS = ssl.create_default_context(cafile=str(home / 'config/root-ca.pem'))
        TLS.check_hostname = False  # Local demo certificate only.
    for user, password in [('admin', admin), ('pressure_reader', reader)]:
        AUTH[user] = 'Basic ' + base64.b64encode(f'{user}:{password}'.encode()).decode()


def restricted_role():
    api = '/_plugins/_security/api/'
    name = 'pressure_reader'
    role = {'cluster_permissions': ['cluster_composite_ops_ro'], 'index_permissions': [{
        'index_patterns': [INDEX], 'allowed_actions': ['read'],
        'dls': json.dumps({'range': {'n': {'lt': VISIBLE}}}),
        'fls': ['~secret'], 'masked_fields': ['private_id']}]}
    call(api + 'roles/' + name, role, method='PUT')
    call(api + 'internalusers/' + name, {'password': os.environ['PRESSURE_READER_PASSWORD']}, method='PUT')
    call(api + 'rolesmapping/' + name, {'users': [name]}, method='PUT')


JVM_OPTIONS = ['-Xms768m', '-Xmx768m']
BASE = 19720
INDEX = 'counts-pressure'
N = 65536
clock = time.monotonic
POOL = futures.ThreadPoolExecutor
SLOW = dict(size=256, sort=[{"n": "asc"}], track_total_hits=True)
FAST = dict(size=0, track_total_hits=True, query={"bool": {"filter": [
    {"term": {"tag": "a"}}, {"range": {"price": {"lt": 32768}}}]}})
EXPECTED = sum((i * 7919) % N < 32768 for i in range(0, N, 7))
RESTRICTED = sum((i * 7919) % N < 32768 for i in range(0, VISIBLE, 7))
SEARCH = '/' + INDEX + '/_search?request_cache=false&allow_partial_search_results=false'
HEAVY = dict(size=0, track_total_hits=True, aggs={"keys": {"terms": {
    "field": "n", "size": 30000, "shard_size": 30000, "order": {"_key": "asc"}}}})


# Keep shard work alive long enough to observe it via the real Tasks API.
HEAVY['aggs'].update({'extra'+str(i): {'terms': {'field': 'price', 'size': i+5, 'shard_size': i+50}}
                      for i in range(24)})


def call(path, body=None, node=0, method=None, tag=None, accept_error=False):
    con = connection(node)
    headers = {"Content-Type": "application/json"}
    if TLS:
        headers['Authorization'] = AUTH['pressure_reader' if path.startswith(SEARCH) else 'admin']
    if tag:
        headers["X-Opaque-Id"] = tag
    if isinstance(body, bytes):
        headers["Content-Type"] = "application/x-ndjson"
    elif body is not None:
        body = json.dumps(body)
    try:
        con.request(method or ("GET" if body is None else "POST"), path, body, headers)
        response = con.getresponse()
        data = response.read()
        if response.status >= 300 and not accept_error:
            raise RuntimeError((node, path, response.status, data[:500]))
        return json.loads(data)
    finally:
        con.close()


def wait(fn, timeout=90, interval=.25):
    deadline = clock() + timeout
    last = None
    while clock() < deadline:
        try:
            last = fn()
            if last:
                return last
        except (OSError, http.client.HTTPException, RuntimeError) as e:
            last = str(e)
        time.sleep(interval)
    raise AssertionError((fn, last))


def health():
    return call('/_cluster/health')


def ready():
    state = health()
    return state['number_of_nodes'] == 3 and state['status'] == 'green' and not state['relocating_shards']


def start(home, work, i):
    local = work / str(i)
    local.mkdir(exist_ok=True)
    options = JVM_OPTIONS + ['-XX:ActiveProcessorCount=2', '-XX:-UseContainerSupport',
               '--enable-native-access=ALL-UNNAMED', '-Xlog:disable']
    args = ['bin/opensearch', '-Ecluster.name=' + work.name, '-Enode.name=pressure' + str(i),
            '-Enode.roles=' + ('data,ingest' if i else 'cluster_manager'),
            '-Enetwork.host=127.0.0.1', '-Ehttp.port=' + str(BASE+i), '-Etransport.port=' + str(BASE+100+i),
            '-Ediscovery.seed_hosts=127.0.0.1:' + str(BASE+100), '-Ecluster.initial_cluster_manager_nodes=pressure0',
            '-Epath.data=' + str(local / 'data'), '-Epath.logs=' + str(local / 'logs'),
            '-Eindices.engine.accelerated.default=false', '-Eindices.memory.native_index_buffer_size=64mb',
            '-Eindices.queries.cache.size=0b', '-Ehttp.compression=false', '-Ehttp.tcp.send_buffer_size=16kb']
    if TLS:
        args.append('-Eplugins.security.allow_default_init_securityindex=true')
    with (local / 'stdout').open('w') as out:
        proc = subprocess.Popen(args, cwd=home, stdout=out, stderr=subprocess.STDOUT,
                                env=dict(os.environ, OPENSEARCH_JAVA_HOME=str(home/'jdk'),
                                         OPENSEARCH_JAVA_OPTS=' '.join(options)))
    print('started', i, proc.pid, flush=True)
    return proc


def setup():
    call('/' + INDEX, {"settings": {"number_of_shards": 4, "number_of_replicas": 1,
        "index.engine.accelerated": ENGINE, "index.queries.cache.enabled": False, "refresh_interval": "-1"},
        "mappings": {"properties": {"n": {"type": "long"}, "price": {"type": "long"},
            "tag": {"type": "keyword"}, "payload": {"type": "keyword", "index": False, "doc_values": False}}}}, method="PUT")
    for offset in range(0, N, 2048):
        lines = []
        for i in range(offset, offset + 2048):
            lines.append(json.dumps({"index": {"_id": str(i)}}))
            lines.append(json.dumps(dict(n=i, price=i * 7919 % N, tag="a" if i % 7 == 0 else "b",
                                         payload="%08d" % i + "x"*1016,
                                         **(dict(secret="hidden", private_id="plain-" + str(i)) if TLS else {}))))
        bulk = call('/' + INDEX + '/_bulk', ('\n'.join(lines) + '\n').encode())
        assert not bulk['errors'], str(bulk['items'][:2])
        if offset % 8192 == 6144:
            call('/' + INDEX + '/_refresh', method="POST")
    wait(ready)
    assert call('/' + INDEX + '/_count')['count'] == N


def stats():
    return [call('/_plugins/accelerated/stats', node=i) for i in range(3)]


def mode(enabled):
    call('/' + INDEX + '/_settings', {'index.search.accelerated': enabled,
                                      'index.fetch.accelerated': enabled}, method="PUT")


def check(data, body):
    assert data['_shards']['successful'] == 4 and not data['timed_out'], data.get('_shards')
    expected = EXPECTED if body == FAST else N
    if TLS:
        expected = RESTRICTED if body == FAST else VISIBLE
    assert data['hits']['total'] == dict(value=expected, relation='eq'), data['hits']['total']
    if body == SLOW:
        hits = data['hits']['hits']
        assert len(hits) == 256
        for i, hit in enumerate(hits):
            assert hit['_source']['n'] == i and hit['_source']['payload'] == "%08d" % i + "x"*1016
            if TLS:
                source = hit['_source']
                assert 'secret' not in source and source['private_id'] and 'plain-' not in source['private_id']
    if body == HEAVY:
        buckets = data['aggregations']['keys']['buckets']
        assert len(buckets) == 30000 and all(b["key"] == i and b["doc_count"] == 1 for i,b in enumerate(buckets))


def main():
    global ENGINE
    cli = argparse.ArgumentParser()
    cli.add_argument('home', type=Path)
    cli.add_argument('work', type=Path)
    cli.add_argument('phase', choices=['setup','proof','bench','alloc','interrupt','partial'])
    cli.add_argument('--security', action='store_true')
    cli.add_argument('--engine', action='store_true', help='Use accelerated indexing for BOTH read modes on fresh data')
    args = cli.parse_args()
    ENGINE = args.engine
    if args.security and args.phase not in ('setup', 'bench', 'alloc'):
        cli.error('TLS pressure mode supports setup, bench and alloc')
    home, work = args.home.resolve(), args.work.resolve()
    work.mkdir(exist_ok=True)
    if args.security:
        security(home, args.phase)
    # Never send the proof requests to unrelated running nodes.
    def ports_available():
        for i in range(3):
            with socket.socket() as sock:
                sock.bind(('127.0.0.1', BASE+i))
        return True
    # The disconnect proof may leave a socket in TIME_WAIT on a just-stopped node.
    wait(ports_available, timeout=75, interval=1)
    nodes = {}
    try:
        for i in range(3):
            nodes[i] = start(home, work, i)
        def startup():
            if any(p.poll() is not None for p in nodes.values()):
                raise AssertionError("node exited, see per-node stdout")
            return ready()
        wait(startup, 160, 1)
        assert health()['cluster_name'] == work.name
        print('ready', health(), flush=True)
        if args.phase == 'setup':
            setup()
            if TLS:
                restricted_role()
        assert call('/' + INDEX + '/_count')['count'] == N
        settings = call('/' + INDEX + '/_settings?flat_settings=true')[INDEX]['settings']
        assert settings['index.engine.accelerated'] == str(ENGINE).lower()
        mode(True)
        for body in (FAST,SLOW,HEAVY):
            check(call(SEARCH, body), body)
        print('verified', [s['accelerated_queries'] for s in stats()], flush=True)
        if args.phase == 'partial':
            from distributed_search import run
            run('http://127.0.0.1:' + str(BASE))
        if args.phase == 'interrupt':
            samples = [interrupt(i % 2 == 1, True) for i in range(6)]
            Path("native-interrupt.json").write_text(json.dumps(samples, indent=2) + "\n")
            print(samples)
            for closed in (True, False):
                assert any(s["native_cancels"] for s in samples if s["disconnect"] == closed), samples
        if args.phase == 'proof':
            proof(home, work, nodes)
        if args.phase in ('bench','alloc'):
            measure(nodes, args.phase)
    finally:
        for p in nodes.values():
            if p.poll() is None:
                p.terminate()
        for p in nodes.values():
            try:
                p.wait(60)
            except subprocess.TimeoutExpired:
                p.kill()
                p.wait()


def tasks(tag):
    payload = call('/_tasks?actions=indices:data/read/search*&detailed=true')
    return {key: task for n in payload["nodes"].values() for key,task in n["tasks"].items()
            if task.get("headers", {}).get("X-Opaque-Id") == tag}


def in_flight(tag, target=None):
    current = tasks(tag)
    for key,t in current.items():
        if t['action'] != 'indices:data/read/search' or not t['cancellable']:
            continue
        children = [k for k,child in current.items() if child.get('parent_task_id') == key
                    and (not target or k.startswith(target + ':'))]
        if children:
            return key, children
    return None


def resources(ports):
    data = call('/_nodes/stats/indices,breaker?filter_path=nodes.*.indices.search.open_contexts,nodes.*.breakers.request.estimated_size_in_bytes,nodes.*.name')
    result = {}
    for n in data['nodes'].values():
        i = int(n['name'][-1])
        if i in ports:
            mem = call('/_plugins/accelerated/stats', node=i)['off_heap_memory']
            result[n['name']] = [n['indices']['search']['open_contexts'],
                                 n['breakers']['request']['estimated_size_in_bytes'], mem['active_scopes']]
    return result


def drained(tag, ports, baseline):
    if tasks(tag):
        return None
    now = resources(ports)
    if len(now) == len(ports) and all(
            ctx == scopes == 0 and breaker <= baseline[name][1]
            for name,(ctx,breaker,scopes) in now.items()):
        return now
    return None


def interrupt(disconnect, native=False):
    body = HEAVY if not native else dict(size=0, aggs={
        't' + str(i): {'terms': {'field': ('n' if i%2 else 'price'), 'size': 5+i, 'shard_size': 50+i}}
        for i in range(32)})
    if TLS and native:
        # TLS task polling includes authorization and a handshake. Keep enough
        # work in flight to observe the task and a native scope before cancelling.
        body['size'] = 1000
        body['aggs'].update({'wide'+str(i): {'terms': {
            'field': 'price', 'size': 1000 + i, 'shard_size': 1500 + i}} for i in range(24)})
    ports = [0,1,2]
    tag = 'pressure-' + uuid.uuid4().hex
    base = resources(ports)
    old = sum(s['off_heap_memory']['cancelled_mid_call'] for s in stats())
    with POOL(1) as pool:
        if disconnect:
            con = connection()
            headers = {'X-Opaque-Id': tag, 'Content-Type':'application/json'}
            if TLS:
                headers['Authorization'] = AUTH['pressure_reader']
            con.request("POST", SEARCH, json.dumps(body), headers)
        else:
            pending = pool.submit(call, SEARCH, body, tag=tag, accept_error=True)
        parent, children = wait(lambda: in_flight(tag), 5, .002)
        if native:
            wait(lambda: any(s["off_heap_memory"]["active_scopes"] for s in stats()), 3, .002)
        t = clock()
        if disconnect:
            con.close()
        else:
            ack = call('/_tasks/' + parent + '/_cancel', method='POST')
            assert any(parent in n.get('tasks',{}) for n in ack['nodes'].values()), ack
            response = pending.result(timeout=30)
            assert 'error' in response and 'cancel' in json.dumps(response['error']).lower(), list(response)
        clean = wait(lambda: drained(tag,ports,base), 15, .01)
        ms = (clock()-t)*1000
    delta = sum(s['off_heap_memory']['cancelled_mid_call'] for s in stats()) - old
    check(call(SEARCH,FAST),FAST)
    return dict(disconnect=disconnect, children_seen=len(children), cleanup_ms=round(ms,2), native_cancels=delta, before=base, after=clean)


def proof(home, work, nodes):
    report = {}
    for reason in ('cancel','disconnect'):
        samples = []
        for _ in range(3):
            samples.append(interrupt(reason=='disconnect', True))
            print(reason, samples[-1], flush=True)
        report[reason] = samples
    shards = '/_cat/shards/' + INDEX + '?format=json&h=shard,prirep,state,node'
    original = call(shards)
    owner = next(s['node'] for s in original if s['prirep']=='p')
    failed = int(owner[-1])
    survivor = 3 - failed
    primary_ids = [s['shard'] for s in original if s['prirep']=='p' and s['node']==owner]
    uid = next(k for k,v in call('/_nodes?filter_path=nodes.*.name')['nodes'].items() if v['name']==owner)
    tag = 'retry-' + uuid.uuid4().hex
    before = resources([0,survivor])
    initial = call('/_plugins/accelerated/stats',node=survivor)['accelerated_queries']
    with POOL(1) as pool:
        retry = pool.submit(call, SEARCH+'&preference=_prefer_nodes:'+uid, HEAVY, tag=tag)
        parent, children = wait(lambda: in_flight(tag, uid), 5, .002)
        assert not retry.done()
        start_time = clock()
        nodes[failed].kill()
        nodes[failed].wait(15)
        # Only one HTTP submission. The coordinator has to find another copy.
        check(retry.result(timeout=60), HEAVY)
        elapsed = clock()-start_time
    executed = call('/_plugins/accelerated/stats',node=survivor)['accelerated_queries'] - initial
    assert executed >= 4, executed
    def promoted():
        rows = call(shards)
        return len([s for s in rows if s['prirep']=='p' and s['state']=='STARTED'
                    and s['node']=='pressure'+str(survivor)]) == 4
    wait(promoted, 60)
    promotion_s = clock()-start_time
    check(call(SEARCH,SLOW), SLOW)
    after = wait(lambda: drained(tag,[0,survivor],before), 15)
    nodes[failed] = start(home,work,failed)
    wait(ready,150,1)
    check(call(SEARCH,SLOW), SLOW)
    check(call(SEARCH,FAST), FAST)
    report['retry'] = dict(failed=owner, promoted_shards=primary_ids, children_seen=len(children),
                           survivor_executions=executed, retry_ms=round(elapsed*1000,2),
                           promotion_ms=round(promotion_s*1000,2), after=after, recovered=health()['status'])
    print(report['retry'])
    Path("replica-proof.json").write_text(json.dumps(report,indent=2)+"\n")


def rss(nodes):
    # Linux resident pages for the three JVMs at the same sampling instant.
    return sum(int(Path('/proc', str(p.pid), 'statm').read_text().split()[1]) for p in nodes.values()) * os.sysconf('SC_PAGE_SIZE')


def counter(snapshot, name):
    return sum(s[name] for s in snapshot)


def measure_case(nodes, engine, body, clients, count, phase, paced=True, rate=None, fetch_enabled=None):
    assert count % clients == 0
    slow = body == SLOW
    encoded = json.dumps(body).encode()
    headers = {'Content-Type': 'application/json'}
    if TLS:
        headers['Authorization'] = AUTH['pressure_reader']
    # Keep routing stable when switching engines.
    path = SEARCH + '&preference=pressure-trial'
    connections = []
    done = threading.Event()
    peak = [0]

    def sample():
        while not done.is_set():
            peak[0] = max(peak[0], rss(nodes))
            done.wait(.02)

    def request(con, throttle, deadline=None):
        if deadline is not None:
            delay = deadline - clock()
            if delay > 0:
                time.sleep(delay)
        # For scheduled arrivals include any wait behind a previous request.
        start_time = clock() if deadline is None else deadline
        con.request('POST', path, encoded, headers)
        response = con.getresponse()
        if response.status != 200:
            raise RuntimeError((response.status, response.read()[:300]))
        if throttle:
            chunks = []
            while True:
                chunk = response.read(16384)
                if not chunk:
                    break
                chunks.append(chunk)
                if not response.isclosed():
                    time.sleep(.001)
            raw = b''.join(chunks)
        else:
            raw = response.read()
        end_time = clock()
        check(json.loads(raw), body)
        return (end_time - start_time)*1000, len(raw), end_time

    # Reuse a warmed connection per closed-loop client.
    with POOL(clients) as pool:
        for _ in range(clients):
            con = connection()
            if slow:
                sock = socket.socket()
                sock.settimeout(90)
                sock.setsockopt(socket.SOL_SOCKET, socket.SO_RCVBUF, 16384)
                sock.connect((con.host, con.port))
                con.sock = TLS.wrap_socket(sock, server_hostname=con.host) if TLS else sock
            connections.append(con)
        def warm(con):
            for _ in range(max(1, 48//clients)):
                request(con, False)
        list(pool.map(warm, connections))
        initial = stats()
        start_rss = rss(nodes)
        peak[0] = start_rss
        sampler = threading.Thread(target=sample)
        sampler.start()
        start = []
        barrier = threading.Barrier(clients, action=lambda: start.append(clock()))
        def work(pair):
            lane, con = pair
            barrier.wait(timeout=30)
            if rate:
                return [request(con, slow and paced, start[0] + i/rate) for i in range(lane, count, clients)]
            return [request(con, slow and paced) for _ in range(count//clients)]
        try:
            samples = [x for batch in pool.map(work, enumerate(connections)) for x in batch]
        finally:
            done.set()
            sampler.join()
            for con in connections:
                con.close()
    duration = max(s[2] for s in samples) - start[0]
    peak[0] = max(peak[0], rss(nodes))
    end = stats()
    def delta(key):
        return counter(end, key) - counter(initial, key)
    timings = sorted(s[0] for s in samples)
    accelerated = delta('accelerated_queries')
    fetches = delta('accelerated_fetches')
    sequential = delta('accelerated_sequential_fetches')
    assert 0 <= sequential <= fetches
    errors = delta('accelerated_errors')
    assert not errors and accelerated == (4 * count if engine == 'native' else 0), (engine, accelerated, count, errors)
    if slow:
        if fetch_enabled is not None:
            assert fetches == (count * body['size'] if fetch_enabled else 0), (engine, fetches)
        elif TLS and not ENGINE:
            assert fetches == 0, (engine, fetches)
        else:
            assert (fetches > 0) == (engine == 'native'), (engine, fetches)
    result = dict(engine=engine, shape='slow_fetch' if slow else 'count', clients=clients, calls=count,
                  seconds=duration, bytes_per_response=statistics.mean(s[1] for s in samples),
                  accelerated=accelerated, native_fetches=fetches, sequential_fetches=sequential, errors=errors)
    if phase == 'bench':
        result.update(rps=count/duration, p95_ms=timings[math.ceil(.95*count)-1],
                      p99_ms=timings[math.ceil(.99*count)-1], start_rss=start_rss, peak_rss=peak[0],
                      latency_ms=[round(x,4) for x in timings])
    else:
        result.update(jvm_bytes=delta('probe_jvm_bytes'), native_bytes=delta('probe_native_bytes'))
        assert result['jvm_bytes'] > 0 and result['native_bytes'] >= 0
        if engine == 'native':
            assert result['native_bytes'] > 0
    return result


def measure(nodes, phase):
    out = Path(('engine-' if ENGINE else '') + ('secure-' if TLS else '') + 'pressure-' + phase + '.jsonl')
    rounds = 2 if phase == 'bench' else 1
    with out.open('w') as log:
        for trial in range(rounds):
            clients_list = [1,8,32,64]
            if trial:
                clients_list.reverse()
            for body in (FAST, SLOW):
                for clients in clients_list:
                    engines = ['java','native']
                    if (trial + int(body == SLOW) + int(clients in (8,64))) % 2:
                        engines.reverse()
                    for engine in engines:
                        mode(engine == 'native')
                        result = measure_case(nodes, engine, body, clients, 256 if phase == 'bench' else 128, phase)
                        result['trial'] = trial+1
                        print(json.dumps(result),file=log,flush=True)
                        print(trial, result['shape'], clients, engine, round(result.get('rps',0),1),
                              result.get('jvm_bytes'), result.get('native_bytes'), flush=True)
    wait(lambda: list(resources([0,1,2]).values()) == [[0,0,0]] * 3, timeout=20)



if __name__ == '__main__':
    main()
