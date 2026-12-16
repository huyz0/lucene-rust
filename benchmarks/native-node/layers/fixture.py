"""One physical Lucene fixture, cloned node state only while stopped."""
import os, sys, hashlib, shutil, subprocess, json, time
from pathlib import Path
import cluster_pressure as cp

cp.BASE=19840
ROOT=Path.cwd()
assert ROOT==Path('/tmp/hot') and __debug__
cp.security(ROOT/'stock-sec','bench')
cp.TLS.check_hostname=True
SEED=ROOT/'fixture'
ACTIVE=ROOT/'trial-data'
GRPC='secure-transport-grpc'
HOMES={'stock':'stock-sec','standard':'head-sec','enhanced':'repo-sec'}

def index(root):
    uuid=(ROOT/'uuid').read_text()
    result,=root.glob('**/indices/'+uuid+'/0/index')
    return result

def manifest(path):
    return {p.name:hashlib.file_digest(p.open('rb'),'sha256').hexdigest()
            for p in sorted(path.glob('_*')) if p.is_file()}

def verify(root):
    observed=manifest(index(root))
    assert observed and observed==json.loads(Path('segments.json').read_text()), 'segment bytes changed'

def start(mode):
    home=ROOT/HOMES[mode]
    seed=not SEED.exists()
    if seed:
        assert mode=='stock' and not ACTIVE.exists()
    else:
        verify(SEED)
        if ACTIVE.exists():
            assert ACTIVE.resolve()==ROOT/'trial-data' and (ACTIVE/'.disposable').exists()
            shutil.rmtree(ACTIVE)
        shutil.copytree(SEED,ACTIVE)
    ACTIVE.mkdir(exist_ok=True)
    (ACTIVE/'.disposable').touch()
    if mode!='stock':
        shutil.copyfile('base32.so',home/'plugins/accelerated-search/native/linux-x86_64/liblucene_ffi.so')
    opts=['bin/opensearch','-Ecluster.name=layer-bench','-Enode.name=single','-Enetwork.host=127.0.0.1',
          '-Ehttp.port=19840','-Etransport.port=19940','-Ediscovery.type=single-node',
          '-Epath.data='+str(ACTIVE),'-Epath.logs='+str(ROOT/'logs34'),
          '-Eindices.queries.cache.size=0b','-Ehttp.compression=false',
          '-Eplugins.security.allow_default_init_securityindex=true',
          '-Eaux.transport.types='+GRPC,'-Eaux.transport.'+GRPC+'.port=19741']
    for k,v in dict(enabled='true',pemcert_filepath='esnode.pem',pemkey_filepath='esnode-key.pem',
                    pemtrustedcas_filepath='root-ca.pem',clientauth_mode='OPTIONAL').items():
        opts.append(f'-Eplugins.security.ssl.aux.{GRPC}.{k}={v}')
    if mode!='stock':
        opts+=['-Eindices.engine.accelerated.default=false','-Eindices.memory.native_index_buffer_size=64mb']
    if mode=='standard':
        opts.append('-Esearch.accelerated.direct.enabled=false')
    with open('node.log','w') as log:
        p=subprocess.Popen(['taskset','-c',os.getenv('LAYER_CPU','0-5'),*opts],cwd=home,stdout=log,stderr=subprocess.STDOUT,
             env=dict(os.environ,OPENSEARCH_JAVA_HOME=str(home/'jdk'),
                OPENSEARCH_JAVA_OPTS='-Xms2g -Xmx2g -XX:ActiveProcessorCount=6 -XX:-UseContainerSupport --enable-native-access=ALL-UNNAMED -Xlog:disable '+os.getenv('LAYER_JVM','')))
    def ready():
        if p.poll()!=None: raise AssertionError('node exited')
        h=cp.health()
        return h['cluster_name']=='layer-bench' and h['status']=='green'
    try:
        cp.wait(ready,timeout=150,interval=.5)
        if not seed:
            verify(ACTIVE)
            assert cp.call('/counts-pressure/_count')['count']==65536
        return p
    except BaseException:
        stop(p)
        raise

def stop(p):
    if p.poll() is None:
        p.terminate()
        try: p.wait(timeout=60)
        except subprocess.TimeoutExpired:
            p.kill()
            p.wait()
            raise

def setup(page_bytes=1024):
    assert not SEED.exists()
    p=start('stock')
    try:
        settings={'number_of_shards':1,'number_of_replicas':0,'index.queries.cache.enabled':False,
                  'index.requests.cache.enable':False,'refresh_interval':'-1','codec':'default'}
        fields={'tag':{'type':'keyword'},'price':{'type':'long'},'n':{'type':'long'},
                'payload':{'type':'keyword','index':False,'doc_values':False}}
        cp.call('/counts-pressure',dict(settings=settings,mappings={'properties':fields}),method='PUT')
        for offset in range(0,65536,2048):
            lines=[]
            for i in range(offset,offset+2048):
                lines.append(json.dumps({'index':{'_id':str(i)}}))
                lines.append(json.dumps(dict(n=i,price=i*7919%65536,tag='a' if i%7==0 else 'b',
                    payload=hashlib.shake_128(str(i).encode()).hexdigest(page_bytes // 2 if i < 100 else 512)),separators=(',',':')))
            assert not cp.call('/counts-pressure/_bulk', ('\n'.join(lines)+'\n').encode())['errors']
        cp.call('/counts-pressure/_refresh',method='POST')
        cp.call('/counts-pressure/_forcemerge?max_num_segments=1&flush=true',method='POST')
        cp.call('/counts-pressure/_settings',{'index.blocks.write':True},method='PUT')
        cp.call('/counts-pressure/_flush?force=true',method='POST')
        meta=cp.call('/counts-pressure/_settings')['counts-pressure']['settings']['index']
        Path('uuid').write_text(meta['uuid'])
        api='/_plugins/_security/api/'
        role=dict(cluster_permissions=['cluster_composite_ops_ro'],
            index_permissions=[dict(index_patterns=[cp.INDEX],allowed_actions=['read'])])
        for path,data in [('roles',role),('internalusers',dict(password=os.environ['PRESSURE_READER_PASSWORD'])),
                          ('rolesmapping',dict(users=['pressure_reader']))]:
            cp.call(api+path+'/pressure_reader',data,method='PUT')
        assert cp.call('/counts-pressure/_count')['count']==65536
    finally:
        stop(p)
    ACTIVE.rename(SEED)
    path=index(SEED)
    hashes=manifest(path)
    assert hashes and len(list(path.glob('*.si')))==1
    Path('segments.json').write_text(json.dumps(hashes,indent=2))
    Path('index-path').write_text(str(path))
    print('sealed',len(hashes),'files',sum((path/k).stat().st_size for k in hashes),flush=True)

if __name__=='__main__': setup()
