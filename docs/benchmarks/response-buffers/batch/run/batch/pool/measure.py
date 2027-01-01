from pathlib import Path
import json,sys,http.client,ssl,base64,struct,secrets,statistics,random,time,hashlib,mmap,os
target,k,label=sys.argv[1:4]
k=int(k)
sealed=target=='secure'
root=Path('../results/batch/pool')
dest=root/label
dest.mkdir(exist_ok=True)
smoke=label.startswith('prep')
test=label.startswith('test')
pw=secrets.token_hex(20)+'Z2!'
user='bat'+secrets.token_hex(5)
def basic(u,p):return {'Authorization':'Basic '+base64.b64encode((u+':'+p).encode()).decode()}
if sealed:
 admin=basic('admin',Path('/tmp/benchmark-pass').read_text().strip())
 read=basic(user,pw)
 conn=http.client.HTTPSConnection('127.0.0.1',19200,timeout=60,context=ssl.create_default_context(cafile='os/config/root-ca.pem'))
else:
 admin=read={}
 conn=http.client.HTTPConnection('127.0.0.1',19200,timeout=60)
def enc(v):return json.dumps(v,separators=(',',':')).encode()
def api(url,obj=None,method='GET',headers=admin,status=200):
 conn.request(method,'/'+url,None if obj==None else enc(obj),headers|{'Content-Type':'application/json'})
 r=conn.getresponse()
 b=r.read()
 assert r.status==status,(r.status,url,b[:180])
 return json.loads(b)
path='fts/_search?request_cache=false'
def stats():return api('_plugins/accelerated/stats')
m=mmap.mmap(os.open('os/logs/ffi.bin',os.O_RDWR),0)
keys=Path('/tmp/keys').read_text().splitlines()
def switch(i):struct.pack_into('<q',m,60104,i)
def snapshot():
 a=dict(zip(keys,struct.iter_unpack('<qq',m)))
 for j,key in enumerate(['materialized','composed','closed','page','transport','pooled','returned','same_address']):a[key]=struct.unpack_from('<qq',m,(1200+j)*16)
 a['server']=struct.unpack_from('<qq',m,1025*16)
 return a
rng=random.Random(33)
words=['word'+str(rng.randrange(1024)) for i in range(512)]
def run(n):
 qs=[enc({'size':n,'_source':True,'query':{'term':{'x':word}}}) for word in words]
 headers=read|{'Content-Type':'application/json'}
 def send(i):
  t=time.perf_counter_ns()
  conn.request('POST','/'+path,qs[i%512],headers)
  r=conn.getresponse()
  b=r.read()
  dt=(time.perf_counter_ns()-t)/1000
  assert r.status==200,(r.status,b[:160])
  return dt,b
 def sample():
  struct.pack_into('<q',m,60112,1)
  send(511)
  pending,total=struct.unpack_from('<qq',m,60112)
  assert pending==0 and total>0,(pending,total)
  return total
 order=[0,1] if smoke else [0,1,2,3]
 sz=max(k*n,.4*n)
 block=4 if smoke or test else max(12,min(112,int(24576/sz)))
 rounds=2 if smoke or test else 12
 ref=None
 valid=4 if smoke or test else max(5,min(32,int(24000/sz)))
 for mode in order:
  switch(mode)
  h=hashlib.sha256()
  ids=hashlib.sha256()
  for i in range(valid):
   obj=json.loads(send(i)[1])
   assert not obj['timed_out'] and not obj['_shards']['failed']
   hits=obj['hits']
   assert len(hits['hits'])==n
   h.update(json.dumps(hits,sort_keys=True).encode())
   for item in hits['hits']:
    src=item['_source']
    if k:assert len(enc(src))==k*1024 and src['pad'].count('p')==len(src['pad'])
    ids.update(enc([item['_id'],item['_score'],src['x']]))
  if ref==None:ref=h.hexdigest()
  assert ref==h.hexdigest(),(n,mode)
  print('verified',n,mode,ref[:12],ids.hexdigest()[:12],flush=True)
  with (dest/'hashes.txt').open('a') as f:print(n,mode,valid,ref,ids.hexdigest(),file=f)
 if not test and not smoke:
  for rep in range(8):
   switch(rep%4)
   for i in range(max(96,block)):send(i)
 for rep in range(2 if test or smoke else 4):
  for mode in order:
   switch(mode)
   for i in range(block):send(i)
 print('warm',n,block,flush=True)
 for j in range(rounds):
  # Four-treatment Williams design. Every mode occupies each position once per cycle.
  series=[(i+j)%4 for i in [0,1,3,2]]
  if smoke:series=order
  for mode in series:
   switch(mode)
   for i in range(3):send(255+i)
   before=stats()
   alloc=sample()
   a=snapshot()
   ts=[]; size=0
   for i in range(block):
    dt,raw=send(i+block*j)
    ts.append(dt);size+=len(raw)
   b=snapshot()
   end=sample()
   after=stats()
   counts={key:after[key]-before[key] for key in ['direct_searches','accelerated_queries','accelerated_fetches','native_source_wraps','native_source_bytes','native_source_fallbacks']}
   spans={key:[b[key][0]-a[key][0],b[key][1]-a[key][1]] for key in b if b[key]!=a[key]}
   row=dict(target=target,k=k,n=n,mode=mode,pair=j,us=ts,heap=(end-alloc)/(block+1),size=size/block,counts=counts,spans=spans)
   with (dest/'blocks.jsonl').open('a') as f:print(json.dumps(row),file=f)
   print(n,j,mode,int(statistics.mean(ts)),int(row['heap']/1024),counts['direct_searches'],[spans.get(key,[0,0])[1] for key in ('NativeCall.lendOwned.','SourceLease.frame.PAGE','page','materialized','transport')],flush=True)
   assert counts['direct_searches']==counts['accelerated_queries']==block+2 and counts['accelerated_fetches']==(block+2)*n,counts
   if mode>=2:assert spans['page'][1]==block and 'NativeCall.lendOwned.' not in spans
   if mode>=2:assert spans['SourceLease.frame.PAGE'][1]==block
   if mode in (1,2):assert spans['transport'][1]==block and 'materialized' not in spans
   if mode==1:assert spans['pooled'][1]==block and 'SourceLease.frame.PAGE' not in spans
   if mode==1:assert spans['SourceLease.fillPool.FILL'][1]==block
 switch(0)
 time.sleep(.25)
 print('live',stats()['native_source_live'],flush=True)
 assert stats()['native_source_live']==0
cleanup=[]
switch(0)
balance=snapshot()
try:
 for _ in range(110):
  try:
   seg=api('fts/_segments')['indices']['fts']['shards']['0'][0]
   if seg['num_search_segments']==1:break
  except Exception as e:err=str(e);conn.close()
  time.sleep(1)
 else:raise RuntimeError(locals().get('err','not ready'))
 assert seg['segments']['_b']['num_docs']==5000000 and seg['segments']['_b']['deleted_docs']==0
 (dest/'segment.json').write_text(json.dumps(seg))
 print(target,k,conn.sock.version() if sealed else 'HTTP',seg['segments']['_b']['size_in_bytes'],flush=True)
 if sealed:
  base='_plugins/_security/api/'
  role=base+'roles/'+user; account=base+'internalusers/'+user
  api(role,{'index_permissions':[{'index_patterns':['fts'],'allowed_actions':['read']}]},'PUT',status=201);cleanup.append(role)
  api(account,{'password':pw,'opendistro_security_roles':[user]},'PUT',status=201);cleanup.insert(0,account)
  assert api('_plugins/_security/authinfo',headers=read)['roles']==[user]
  api('vec/_search',headers=read,status=403)
  api('fts/_update/no-'+user,{'doc':{'x':'x'}},'POST',read,403)
  print('index-only role, other index and update denied',flush=True)
 run(10);run(100)
 end=snapshot()
 print('pool balance',*[end[key][1]-balance[key][1] for key in ['pooled','returned','same_address']],flush=True)
finally:
 switch(0)
 for key in cleanup:api(key,method='DELETE')
