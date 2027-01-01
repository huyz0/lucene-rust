from pathlib import Path
from statistics import mean,median
from math import ceil
import random,csv,sys,json
root=Path('./pool')
names=['default','Netty pool','native batch','batch then heap']
def pct(t,q):
 return sorted(t)[ceil(q*len(t))-1]
def save(name,rows):
 if not rows:return
 with (root/name).open('w', newline='') as f:
  w=csv.DictWriter(f,fieldnames=rows[0].keys(),lineterminator=chr(10))
  w.writeheader()
  for r in rows:w.writerow({k:round(v,4) if isinstance(v,float) else v for k,v in r.items()})
summary=[];diffs=[];hashes={}
rng=random.Random(89)
for target in ['secure','plain']:
 for k in [0,4,8,16,64]:
  d=root/(target+str(k))
  if not (d/'blocks.jsonl').exists():continue
  for line in (d/'hashes.txt').read_text().splitlines():
   n,mode,c,full,ids=line.split()
   for key,val in [((k,n,c),full),((n,c),ids)]:
    if key in hashes and hashes[key]!=val:print('different hashes',key,val,hashes[key])
    hashes[key]=val
  rows=[json.loads(l) for l in (d/'blocks.jsonl').read_text().splitlines()]
  for n in (10,100):
   metrics=[];blocks=[]
   for mode in range(4):
    rr=sorted((r for r in rows if r['n']==n and r['mode']==mode),key=lambda r:r['pair'])
    assert [r['pair'] for r in rr]==list(range(12))
    times=[t for r in rr for t in r['us']]
    blocks.append([mean(r['us']) for r in rr])
    def counter(key,i=1):
     return sum(r['spans'].get(key,[0,0])[i] for r in rr)/len(times)
    assert all(r['counts']['native_source_fallbacks']==0 for r in rr)
    assert counter('page')==(mode>=2)
    assert counter('NativeCall.lendOwned.')==(n if mode==0 else 0)
    rec=dict(path=target,kib=k,hits=n,mode=names[mode],requests=len(times),mean_us=mean(times),median_us=median(times),p95_us=pct(times,.95),p99_us=pct(times,.99),heap_kib=mean(r['heap'] for r in rr)/1024,bytes_http=mean(r['size'] for r in rr),doc_calls=counter('NativeCall.lendOwned.'),page_calls=counter('SourceLease.frame.PAGE')+counter('SourceLease.fillPool.FILL'),pooled=counter('pooled'),same_address=counter('same_address'),returned=counter('returned'),native_us=(counter('NativeCall.lendOwned.',0)+counter('SourceLease.frame.PAGE',0)+counter('SourceLease.fillPool.FILL',0))/1000,releases=counter('NativeCall.lend.FREE_BYTES')+counter('SourceLease.free.FREE_BYTES'),replay_copy=counter('copy.NativeStoredFieldsReader.replay'),transport_wrap=counter('transport'),materialize=counter('materialized'),closes=counter('closed'))
    summary.append(rec)
    metrics.append(rec)
   for control,m in [(0,1),(2,1),(3,1),(0,2),(0,3)]:
    x=metrics[control];y=metrics[m]
    a,b=blocks[control],blocks[m]
    delta=[v-u for u,v in zip(a,b)]
    bs=[mean(rng.choices(delta,k=len(delta))) for _ in range(5000)]
    lo=pct(bs,.025);hi=pct(bs,.975)
    row=dict(path=target,kib=k,hits=n,control=names[control],trial=names[m],delta_us=mean(delta),lo_us=lo,hi_us=hi,wins=sum(i<0 for i in delta))
    for key in ['mean_us','median_us','p95_us','heap_kib']:row[key+'_pct']=100*(y[key]/x[key]-1)
    diffs.append(row)
   print(target,k,n,' '.join(str(round(x['mean_us'])) for x in metrics),*[f"{d['mean_us_pct']:+.1f}%"+('!' if d['lo_us']*d['hi_us']>0 else '') for d in diffs[-5:-1]],'heap',round(diffs[-5]['heap_kib_pct'],1))
save('summary.csv',summary);save('comparisons.csv',diffs)
