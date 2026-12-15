"""Run one arm at a time. Warmup and measured calls are tagged separately."""
from fixture import *
import random, csv, itertools, statistics
from contextlib import contextmanager

NATIVE={'standard','enhanced'}
LOCAL={'lucene','engine','ffm'}
ALL=sorted(LOCAL|NATIVE|{'stock'})
SEED_NUMBER=341219
CLASSPATH='runner:node34:repo-classes:lib/*:shared/*:modules/lang-painless/*'
FIELDS='fork mode layer shape clients stage calls elapsed_ns process_ns sum_ns p50_ns p95_ns p99_ns all_calls query fetch cpu_ns rss_kb'.split()

def ticks(p):
    fields=Path('/proc',str(p.pid),'stat').read_text().rsplit(')',1)[1].split()
    return (int(fields[11])+int(fields[12]))*1000000000//os.sysconf('SC_CLK_TCK')

def rss(p):
    return int(next(l for l in Path('/proc',str(p.pid),'status').read_text().splitlines() if l.startswith('VmRSS:')).split()[1])

def stats(mode):
    if mode in NATIVE:
        data=cp.call('/_plugins/accelerated/stats')
        assert data['off_heap_memory']['query_cache']['limit_in_bytes']==0
        return tuple(data.get(k,0) for k in ['accelerated_queries','accelerated_fetches','accelerated_errors'])
    return 0,0,0

@contextmanager
def launch(mode):
    path=index(SEED)
    verify(SEED)
    node=None
    if mode=='ffm':
        shutil.copyfile('base32.so',ROOT/'repo-sec/plugins/accelerated-search/native/linux-x86_64/liblucene_ffi.so')
    java=['java','--add-modules=jdk.incubator.vector','-Xms1g','-Xmx1g','--enable-native-access=ALL-UNNAMED','-XX:ActiveProcessorCount=6']
    if mode=='engine':
        segments,=path.glob('segments_*')
        cmd=['./engine',str(path),segments.name]
    elif mode in LOCAL:
        main = ('org.lucenerust.opensearch.SequentialLayer' if mode == 'sequential'
                else 'org.lucenerust.opensearch.LocalLayer')
        cmd=java+['-cp',CLASSPATH,main,mode,str(path)]
    else:
        node=start(mode)
        cmd=java[:-1]+['-XX:ActiveProcessorCount=2','-cp','runner:node34:lib/*:modules/transport-grpc/*',
                        'bench.Wire','stock-sec/config/root-ca.pem']
    try:
        with subprocess.Popen(['taskset','-c',os.getenv('WIRE_CPU','6,7') if node else os.getenv('LAYER_CPU','0-5'),*cmd],stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE,text=True,bufsize=1) as runner:
            try:
                yield node,runner
            finally:
                runner.stdin.close()
                try: runner.wait(timeout=15)
                except subprocess.TimeoutExpired: runner.kill()
    finally:
        if node:
            stop(node)
            verify(ACTIVE)
        verify(SEED)

def invoke(layer,shape,n,ms,runner):
    if layer=='node':
        path=f'/_plugins/layer_bench?clients={n}&ms={ms}&page={str(shape=="page").lower()}'
        con=cp.connection()
        try:
            con.request('POST',path,b'',{'Authorization':cp.AUTH['pressure_reader']})
            response=con.getresponse()
            data=response.read()
            if response.status!=200: raise AssertionError((response.status,data[:500]))
            return json.loads(data)['row']
        finally: con.close()
    prefix='' if layer in ('core','ffm') else layer+' '
    runner.stdin.write(f'{prefix}{shape} {n} {ms}\n')
    runner.stdin.flush()
    for line in runner.stdout:
        if line.startswith('ROW '): return line[4:].strip()
    raise RuntimeError('runner failed '+str(runner.poll()))

def run(fork,mode,smoke=False):
    rng=random.Random(f'{SEED_NUMBER}-{fork}-{mode}')
    routes=['ffm' if mode=='ffm' else 'core'] if mode in LOCAL else ['node','https','grpc']
    types=list(itertools.product(routes,['count','page']))
    folder=Path('smoke' if smoke else 'measurements')
    folder.mkdir(exist_ok=True)
    target=folder/f'{fork}-{mode}.csv'
    if target.exists() and not smoke: return
    print('starting',fork,mode,time.ctime(),flush=True)
    with launch(mode) as (node,runner), target.with_suffix('.tmp').open('w') as fp:
        out=csv.writer(fp)
        out.writerow(FIELDS)
        def one(layer,shape,n,stage,ms):
            before=stats(mode)
            p=node or runner
            t=ticks(p)
            values=list(map(int,invoke(layer,shape,n,ms,runner).split(',')))
            cpu=ticks(p)-t
            q,f,e=[b-a for a,b in zip(before,stats(mode))]
            if layer=='core' and mode=='engine': values.append(-1)
            assert len(values)==8 and values[0]>=n and values[1]>=ms*1000000
            assert e==0 and min(q,f)>=0
            if mode in NATIVE:
                assert q==values[7],(mode,layer,shape,q,values[7])
            out.writerow([fork,mode,layer,shape,n,stage,*values,q,f,cpu,rss(p)])
            fp.flush()
            print(fork,mode,stage,layer,shape,n,round(values[0]*1e9/values[1]),q,f,flush=True)
            return values[0]*1e9/values[1]
        if smoke:
            for layer,shape in types:
                for n in [8,64]: one(layer,shape,n,'smoke',400)
        else:
            # Each JVM or native process receives at least 60 s of mixed traffic.
            # Repeat to a maximum of 120 s when adjacent aggregate rates still drift.
            previous=None
            for block in range(4):
                rng.shuffle(types)
                rates={(layer,shape):one(layer,shape,8,'warm',30000//len(types)) for layer,shape in types}
                if previous:
                    drift=statistics.median(abs(rates[k]/previous[k]-1) for k in types)
                    if drift<=0.12: break
                previous=rates
            cells=[(*t,n) for t in types for n in [1,8,32,64]]
            rng.shuffle(cells)
            for layer,shape,n in cells: one(layer,shape,n,'measure',4000)
    target.with_suffix('.tmp').replace(target)

if __name__=='__main__':
    if sys.argv[1:]:
        for mode in sys.argv[1:]: run(0,mode,True)
    else:
        order=random.Random(SEED_NUMBER)
        for fork in range(1,6):
            modes=ALL.copy()
            order.shuffle(modes)
            for mode in modes: run(fork,mode)
