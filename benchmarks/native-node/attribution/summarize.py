"""Aggregate raw observations. JVM elapsed times are worker time, not a latency waterfall."""
from pathlib import Path
from collections import defaultdict
import csv,json,sys

root=Path(sys.argv[1]) if len(sys.argv)>1 else Path(__file__).parent/'results'
def table(name,rows):
    with (root/(name+'.csv')).open('w',newline='') as f:
        w=csv.DictWriter(f,fieldnames=list(rows[0]),lineterminator='\n')
        w.writeheader()
        for row in rows:w.writerow({k:round(v,5) if isinstance(v,float) else v for k,v in row.items()})

def group(name):
    if name=='unscoped':return name
    if 'memory_scope' in name:return 'scope'
    if 'prefetch' in name:return 'prefetch'
    if 'document' in name or 'stored' in name or 'source' in name:return 'fetch'
    if 'search_sorted' in name:return 'sorted_query'
    if 'search' in name or 'count' in name or 'doc_freq' in name:return 'query'
    if 'reader' in name or 'view' in name:return 'reader'
    return 'other_native'

def add(target,x):
    for i,n in enumerate(x):target[i]+=n

cases={}
for file in sorted(root.glob('*.jsonl')):
    for r in map(json.loads,file.read_text().splitlines()):
        key=(r['topology'],r['variant'],r['shape'],r['clients'])
        pair=cases.setdefault(key,{})
        assert r['run'] not in pair
        pair[r['run']]=r
summary=[]
phase=[]
functions=[]
for key,pair in sorted(cases.items()):
    plain,profile=pair['timing'],pair['profile']
    n=plain['calls']
    assert n==profile['calls']
    base=dict(zip(('topology','variant','shape','clients'),key))
    assert plain['query']==profile['query'] and plain['direct']==profile['direct']
    sums=defaultdict(lambda:[0]*6)
    for node in profile['phases']:
        role='local' if key[0]=='local' else 'coordinator' if not node['node'] else 'data'+str(node['node'])
        for lang,items in [('jvm',node['jvm']),('native',node['rust'])]:
            for name,values in items.items():
                if lang=='native':
                    functions.append(dict(**base,role=role,function=name,calls=values[0]/n,
                        elapsed_us=values[1]/n/1000,cpu_us=values[2]/n/1000,allocated_B=values[3]/n,copy_B=values[4]/n))
                    name=group(name)
                for who in (role,'cluster'):
                    add(sums[who,lang,name],values)
    totals=defaultdict(float)
    for (who,lang,name),v in sorted(sums.items()):
        count,ns,cpu,alloc,copy,segment=(x/n for x in v)
        if name=='process':
            if who=='cluster':
                totals['process_cpu_ms']=cpu/1e6
                totals['jvm_bytes']=alloc
            continue
        if not any(v):continue
        assert min(v)>=0,(key,name,v)
        phase.append(dict(**base,role=who,layer=lang,phase=name,calls=count,elapsed_us=ns/1000,
                          cpu_us=cpu/1000,allocated_B=alloc,array_or_memcpy_B=copy,segment_B=segment))
        if who!='cluster':continue
        if lang=='native':
            totals['native_bytes']+=alloc
            totals['native_cpu_ms']+=cpu/1e6
            totals['native_elapsed_ms']+=ns/1e6
        elif name=='downcall':
            totals['downcall_ms']+=ns/1e6
        elif name.endswith('_queue'):
            totals['queue_ms']+=ns/1e6
            totals['matched']+=count
        elif name=='submitted':
            totals['submitted']+=count
        else:
            totals['scoped_jvm_cpu_ms']+=cpu/1e6
            totals['scoped_jvm_bytes']+=alloc
        totals[lang+'_copy']+=copy
        totals['ffm_copy']+=segment
    if key[1]!='stock':assert totals['native_cpu_ms']>0 and totals['native_bytes']>0
    assert totals['process_cpu_ms']>0 and totals['jvm_bytes']>0
    summary.append(dict(**base,requests=n,rps=plain['rps'],mean_ms=plain['mean_ms'],p95_ms=plain['p95_ms'],
        p99_ms=plain['p99_ms'],headers_ms=plain['headers_ms'],body_ms=plain['body_ms'],took_ms=plain['took_ms'],
        response_B=plain['response_bytes'],clean_cpu_ms=sum(plain['process_cpu_ms']),
        profile_cpu_ms=totals['process_cpu_ms'],jvm_scoped_cpu_ms=totals['scoped_jvm_cpu_ms'],
        native_cpu_ms=totals['native_cpu_ms'],residual_cpu_ms=totals['process_cpu_ms']-totals['scoped_jvm_cpu_ms']-totals['native_cpu_ms'],
        downcall_ms=totals['downcall_ms'],native_elapsed_ms=totals['native_elapsed_ms'],
        queue_work_ms=totals['queue_ms'],matched_tasks=totals['matched'],submitted_tasks=totals['submitted'],
        heap_B=totals['jvm_bytes'],scoped_heap_B=totals['scoped_jvm_bytes'],native_B=totals['native_bytes'],
        alloc_B=totals['jvm_bytes']+totals['native_bytes'],java_arraycopy_B=totals['jvm_copy'],
        ffm_copy_B=totals['ffm_copy'],native_memcpy_B=totals['native_copy'],
        observed_copy_B=totals['jvm_copy']+totals['ffm_copy']+totals['native_copy'],
        query_calls=plain['query'],direct_calls=plain['direct'],fetch_calls=plain['fetch'],
        profile_slowdown=profile['mean_ms']/plain['mean_ms']))
table('summary',summary)
table('phases',phase)
table('functions',functions)
print(len(summary),'paired cases;',sum(x['requests'] for x in summary),'requests per pass')
