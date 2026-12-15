"""Disposable sbx comparison. Run with the native-node and e2e helpers on PYTHONPATH."""
import os, sys, time, subprocess, csv, json, socket, shutil, math, statistics
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
import cluster_pressure as cp

variant, topology, run = sys.argv[1:]
assert variant in ('stock','standard','direct','enhanced') and topology in ('local','sec')
assert run in ('timing','profile','native')
local = topology == 'local'
stock = variant == 'stock'
direct = variant == 'direct'
assert not direct or local
build = 'stock' if stock else ('repo' if variant == 'enhanced' else 'head')
home = Path(build+'-'+topology).resolve()
work = Path('data-'+build+'-'+topology).resolve()
work.mkdir(exist_ok=True)
cp.SEARCH = '/'+cp.INDEX+'/_search?request_cache=false'
cp.BASE = 19840
NODES = 1 if local else 3
SHARDS = 1 if local else 4
profile = run != 'timing'
default_buffer = os.getenv('DEFAULT_BUFFER') == '1'
tag = '-'.join((topology,variant,run))
out = Path('native32' if run == 'native' else 'default32' if default_buffer else 'results32',tag+'.jsonl')
out.parent.mkdir(exist_ok=True)
nodes = {}
if not stock:
    shutil.copyfile('probe32.so' if profile else 'base32.so',
                    home/'plugins/accelerated-search/native/linux-x86_64/liblucene_ffi.so')
if not local:
    cp.security(home,'bench')

def launch(i, extra=()):
    root = work/str(i)
    root.mkdir(exist_ok=True)
    args = ['bin/opensearch','-Ecluster.name='+work.name,'-Enode.name=pressure'+str(i),
            '-Enetwork.host=127.0.0.1','-Ehttp.port='+str(cp.BASE+i),'-Etransport.port='+str(cp.BASE+100+i),
            '-Epath.data='+str(root/'data'),'-Epath.logs='+str(root/'logs'),
            '-Eindices.queries.cache.size=0b','-Ehttp.compression=false']
    if not default_buffer:args.append('-Ehttp.tcp.send_buffer_size=16kb')
    if local:
        args.append('-Ediscovery.type=single-node')
    else:
        args += ['-Enode.roles='+('data,ingest' if i else 'cluster_manager'),
                 '-Ediscovery.seed_hosts=127.0.0.1:'+str(cp.BASE+100),
                 '-Ecluster.initial_cluster_manager_nodes=pressure0',
                 '-Eplugins.security.allow_default_init_securityindex=true']
    if not stock:
        args += ['-Eindices.engine.accelerated.default=false','-Eindices.memory.native_index_buffer_size=64mb']
    if build == 'head':
        args.append('-Esearch.accelerated.direct.enabled='+str(direct).lower())
    options = '-Xms1280m -Xmx1280m -XX:ActiveProcessorCount=2 -XX:-UseContainerSupport --enable-native-access=ALL-UNNAMED -Xlog:disable'
    if run == 'profile':
        options += ' '+Path('opts32').read_text().strip()
    with (root/'stdout').open('w') as stream:
        return subprocess.Popen([*args, *extra],cwd=home,stdout=stream,stderr=subprocess.STDOUT,
            env=dict(os.environ,OPENSEARCH_JAVA_HOME=str(home/'jdk'),OPENSEARCH_JAVA_OPTS=options))

def ready():
    if any(p.poll() is not None for p in nodes.values()):
        raise AssertionError('node exited')
    h = cp.health()
    return h['number_of_nodes']==NODES and h['status']=='green' and not h['relocating_shards']

def setup():
    # Same document generator as cluster_pressure, identical refresh batches in every case.
    settings = {'number_of_shards':SHARDS,'number_of_replicas':0 if local else 1,
                'index.queries.cache.enabled':False,'refresh_interval':'-1'}
    if not stock:
        settings['index.engine.accelerated']=True
    cp.call('/'+cp.INDEX,dict(settings=settings,mappings={'properties':{'n':{'type':'long'},'price':{'type':'long'},
        'tag':{'type':'keyword'},'payload':{'type':'keyword','index':False,'doc_values':False}}}),method='PUT')
    for offset in range(0,cp.N,2048):
        lines=[]
        for i in range(offset,offset+2048):
            lines.append(json.dumps({'index':{'_id':str(i)}}))
            lines.append(json.dumps(dict(n=i,price=i*7919%cp.N,tag='a' if i%7==0 else 'b',
                payload='%08d'%i+'x'*1016, **({} if local else dict(secret='hidden',private_id='plain-'+str(i))))))
        assert not cp.call('/'+cp.INDEX+'/_bulk', ('\n'.join(lines)+'\n').encode())['errors']
        if offset%8192==6144:
            cp.call('/'+cp.INDEX+'/_refresh',method='POST')
    cp.wait(ready)
    if not local:
        cp.restricted_role()

def verify(data,body):
    assert data['_shards']['successful']==SHARDS and not data.get('timed_out',False)
    total = (cp.EXPECTED if local else cp.RESTRICTED) if body==cp.FAST else (cp.N if local else cp.VISIBLE)
    h = data['hits']
    assert h['total']==dict(value=total,relation='eq'),h['total']
    assert len(h['hits'])==body['size']
    for i,hit in enumerate(h['hits']):
        s=hit['_source']
        assert str(i)==hit['_id'] and hit['sort']==[i] and s['n']==i and s['price']==i*7919%cp.N
        assert s['tag']==('a' if i%7==0 else 'b') and s['payload']=='%08d'%i+'x'*1016
        if not local:
            assert 'secret' not in s and s['private_id'] and 'plain-' not in s['private_id']

def read_table(path,native=False):
    result={}
    for row in csv.reader(path.open()):
        key = symbols[int(row[0])] if native else row[0]
        result[key]=list(map(int,row[1:]))
    return result

def ticks():
    # Clean, low-overhead process CPU. Includes VM, GC and compiler threads.
    result=[]
    for p in nodes.values():
        fields=Path('/proc',str(p.pid),'stat').read_text().rsplit(')',1)[1].split()
        result.append((int(fields[11])+int(fields[12]))/os.sysconf('SC_CLK_TCK'))
    return result

def sample(i):
    pid=nodes[i].pid
    stats = {} if stock else cp.call('/_plugins/accelerated/stats',node=i)
    counters = {k:stats.get(k,0) for k in ['accelerated_queries','accelerated_fetches','direct_searches','accelerated_errors']}
    if not profile:
        return counters,{},{}
    j={}
    if run == "profile":
        base=Path('snapshot-'+str(pid))
        request=base.with_suffix('.request')
        request.touch()
        cp.wait(lambda:not request.exists(),timeout=10,interval=.002)
        j=read_table(base.with_suffix('.csv'))
    native=Path('native-'+str(pid)+'.csv')
    r={}
    if not stock:
        # The periodic memory poller can publish a snapshot at the same time.
        # Reject empty, truncated or changing files.
        for _ in range(100):
            try:
                first=native.read_bytes()
                r=read_table(native,True)
                if (first.endswith(b'\n') and native.read_bytes()==first and 'ffi_memory_stats' in r
                        and all(len(v)==5 for v in r.values())):
                    break
            except (IndexError, ValueError):
                pass
            time.sleep(.002)
        else:
            raise AssertionError('no complete native snapshot')
    return counters,j,r

def diff(a,b):
    return {k:[v[i]-a.get(k,[0]*len(v))[i] for i in range(len(v))] for k,v in b.items()}

def case(body,clients,count,pace):
    headers={'Content-Type':'application/json'}
    if not local:
        headers['Authorization']=cp.AUTH['pressure_reader']
    payload=json.dumps(body).encode()
    path=cp.SEARCH+'&preference=pressure-trial'
    connections=[cp.connection() for _ in range(clients)]
    def request(con,slow):
        t=time.perf_counter_ns()
        con.request('POST',path,payload,headers)
        response=con.getresponse()
        first=time.perf_counter_ns()
        chunks=[]
        while True:
            block=response.read(16384 if slow else None)
            if not block: break
            chunks.append(block)
            if not slow or response.isclosed(): break
            time.sleep(.001)
        end=time.perf_counter_ns()
        raw=b''.join(chunks)
        assert response.status==200,response.status
        data=json.loads(raw)
        verify(data,body)
        return (end-t,first-t,end-first,len(raw),data.get('took'),end)
    def warm(con):
        for _ in range(max(2,96//clients)): request(con,False)
    def work(con):
        gate.wait(timeout=30)
        return [request(con,pace) for _ in range(count//clients)]
    import threading
    start=[]
    gate=threading.Barrier(clients,action=lambda:start.append(time.perf_counter_ns()))
    with ThreadPoolExecutor(clients) as pool:
        try:
            list(pool.map(warm,connections))
            before=list(pool.map(sample,nodes))
            begin_cpu=ticks()
            samples=[x for batch in pool.map(work,connections) for x in batch]
            end_cpu=ticks()
            after=list(pool.map(sample,nodes))
        finally:
            for con in connections:con.close()
    phases=[]
    def counter(key):return sum(b[0][key]-a[0][key] for a,b in zip(before,after))
    q=counter('accelerated_queries')
    fast=counter('direct_searches')
    assert not counter('accelerated_errors')
    if direct and body['size'] <= 100: assert fast==count,(body,fast,count)
    elif not stock: assert q==count*SHARDS and fast==0,(q,count,fast)
    if profile:
        for i,(a,b) in enumerate(zip(before,after)):
            phases.append(dict(node=i,jvm=diff(a[1],b[1]),rust=diff(a[2],b[2])))
    ms=sorted(r[0]/1e6 for r in samples)
    return dict(topology=topology,variant=variant,run=run,clients=clients,calls=count,
        shape='count' if body==cp.FAST else 'paced' if pace else 'large' if local and body['size']==256 else 'page',
        rps=count*1e9/(max(x[-1] for x in samples)-start[0]),mean_ms=statistics.mean(ms),
        p95_ms=ms[math.ceil(.95*count)-1],p99_ms=ms[math.ceil(.99*count)-1],
        headers_ms=statistics.mean(r[1] for r in samples)/1e6,body_ms=statistics.mean(r[2] for r in samples)/1e6,
        took_ms=statistics.mean(r[4] for r in samples),response_bytes=statistics.mean(r[3] for r in samples),
        process_cpu_ms=[(end-begin)*1000/count for begin,end in zip(begin_cpu,end_cpu)],query=q,direct=fast,fetch=counter('accelerated_fetches'),phases=phases)

if profile and not stock:
    symbols=json.loads(Path('symbols.json').read_text())
if __name__ == "__main__":
    try:
        for i in range(NODES):
            for port in (cp.BASE+i,cp.BASE+100+i):
                with socket.socket() as test:
                    test.setsockopt(socket.SOL_SOCKET,socket.SO_REUSEADDR,1)
                    test.bind(('127.0.0.1',port))
        for i in range(NODES):nodes[i]=launch(i)
        cp.wait(ready,timeout=180,interval=.5)
        assert cp.health()['cluster_name']==work.name
        if not (work/'built').exists():
            setup()
            (work/'built').touch()
        assert cp.call('/'+cp.INDEX+'/_count')['count']==cp.N
        if not stock:cp.mode(True)
        for body in (cp.FAST,cp.SLOW):verify(cp.call(cp.SEARCH,body),body)
        print(tag,'ready',flush=True)
        with out.open('w') as f:
            for clients in (1,8,64):
                page = dict(cp.SLOW, size=100) if local else cp.SLOW
                cases = [(cp.FAST,False),(page,False),(page,True)]
                if local: cases.append((cp.SLOW,False))
                for body,pace in cases:
                    row=case(body,clients,256 if clients==64 else 128,pace)
                    print(json.dumps(row),file=f,flush=True)
                    print(tag,clients,row['shape'],round(row['rps'],1),flush=True)
        for i in nodes:
            assert 'Attribution instrumentation failed' not in (work/str(i)/'stdout').read_text()
    finally:
        for p in nodes.values():
            if p.poll() is None:p.terminate()
        for p in nodes.values():
            try:p.wait(timeout=30)
            except subprocess.TimeoutExpired:
                p.kill()
                p.wait()
