"""Matched node requests. Run in isolated sbx with cluster_pressure.py and the e2e helpers on PYTHONPATH."""
import cluster_pressure as cp
import json,os,subprocess,sys
from pathlib import Path

tag=os.environ["TRIAL"]
borrow="true" if "borrow" in tag else "false"
reuse="true" if "reuse" in tag else "false"
original=cp.subprocess.Popen
def process(args,*a,**kw):
    if isinstance(args,list) and args[0]=='bin/opensearch':
        kw['env']['OPENSEARCH_JAVA_OPTS']+=f' -Dbench.borrow={borrow} -Dbench.reuse={reuse}'
        if 'large' in tag:
            kw['env']['OPENSEARCH_JAVA_OPTS']=kw['env']['OPENSEARCH_JAVA_OPTS'].replace('768m','1280m')
        if 'forced' in tag:
            kw['env']['OPENSEARCH_JAVA_OPTS']+=' -Dopensearch.use_unpooled_allocator=true'
        if 'pool' in tag:
            kw['env']['OPENSEARCH_JAVA_OPTS']+=' -Dopensearch.use_unpooled_allocator=false'
    return original(args,*a,**kw)
cp.subprocess.Popen=process
def record(nodes,start):
    for i,p in nodes.items():
        command=['jdk/bin/jcmd',str(p.pid)]
        if start:
            command+=['JFR.start','name=search','settings=profile','maxsize=80m']
        else:
            command+=['JFR.stop','name=search','filename='+str(Path(f'{tag}-{i}.jfr').resolve())]
        print(subprocess.check_output(command,text=True).strip(),flush=True)

def measure(nodes,phase):
    if 'large' in tag:
        expected='unpooled' if 'forced' in tag else 'opensearch_configured'
        for i in nodes:
            lines=(Path(sys.argv[2])/str(i)/'stdout').read_text().splitlines()
            line=next(l for l in lines if 'creating NettyAllocator' in l)
            print(line,flush=True)
            assert 'name='+expected in line, line
    alloc=phase=='alloc'
    profile='profile' in tag
    output=Path(tag+'-'+phase+'.jsonl')
    with output.open('w') as out:
        if profile: record(nodes,True)
        try:
            for rep in range(1 if alloc or profile else 2):
                cases=[(cp.FAST,False),(cp.SLOW,False),(cp.SLOW,True)]
                if 'large' in tag: cases=cases[1:]
                if profile: cases=[(cp.SLOW,False)]
                for body,paced in cases:
                    for clients in ([32] if profile else ([64] if 'large' in tag else [8,64])):
                        order=['java','native'] if 'base' in tag or 'pair' in tag else ['native']
                        if profile: order=['native']
                        if rep: order.reverse()
                        for engine in order:
                            cp.mode(engine=='native')
                            n=1024 if profile else (128 if alloc else 256)
                            row=cp.measure_case(nodes,engine,body,clients,n,phase,paced=paced)
                            row.update(variant=tag,rep=rep,paced=paced)
                            print(json.dumps(row),file=out,flush=True)
                            print(tag,rep,engine,row['shape'],clients,paced,round(row.get('rps',0),1),row.get('native_bytes'),flush=True)
        finally:
            if profile: record(nodes,False)
    cp.wait(lambda:list(cp.resources([0,1,2]).values())==[[0,0,0]]*3,timeout=20)

cp.measure=measure
cp.main()
