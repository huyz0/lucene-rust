import client as c, secrets, concurrent.futures, time, struct
from pathlib import Path
role='spike'+secrets.token_hex(5)
pwd=secrets.token_hex(24)+'!Ac7'
admin=c.identity
access='Basic '+c.base64.b64encode((role+':'+pwd).encode()).decode()
api='_plugins/_security/api/'
idx='checks-'+role
r=c.random.Random(13)
v=c.payload(True,r)
def search(q,**options):
 return c.req('POST',idx+'/_search?request_cache=false',{'size':10,'query':q,**options})[1]['hits']['hits']
def stats():
 return struct.unpack_from('<6q',Path('os/logs/ffi.bin').read_bytes(),1200*16)[1::2]
term={'term':{'body':'shared'}}
knn={'knn':{'x':{'vector':v,'k':10}}}
cleanup=[]
try:
 c.create(idx,True)
 cleanup.append(idx)
 c.req('PUT',idx+'/_mapping',{'properties':{'team':{'type':'keyword'},'body':{'type':'text'},'private_field':{'type':'keyword'},'masked':{'type':'keyword'},'pad':{'type':'keyword','index':False,'doc_values':False}}})
 docs={}
 for i in range(48):
  doc={'x':v if i==0 else c.payload(True,r),'team':'blue' if i%2 else 'red','body':'shared','private_field':'secret','masked':'original','pad':'p'*[8,900,1024,1500,8192,17000,65000,69000][i%8]}
  docs[str(i)]=doc
  c.req('PUT',idx+'/_doc/'+str(i),doc)
 c.req('POST',idx+'/_refresh')
 c.req('PUT',api+'roles/'+role,{'index_permissions':[{'index_patterns':[idx],'allowed_actions':['read'],'dls':'{"term":{"team":"blue"}}','fls':['~private_field'],'masked_fields':['masked']}]})
 cleanup.append(api+'roles/'+role)
 c.req('PUT',api+'internalusers/'+role,{'password':pwd,'opendistro_security_roles':[role]})
 cleanup.append(api+'internalusers/'+role)
 for q in [term,knn]:
  c.identity=admin
  a=search(q)
  assert len(a)==10 and any(h['_source']['team']=='red' for h in a)
  assert all(h['_source']['pad']==docs[h['_id']]['pad'] for h in a)
  c.identity=access
  b=search(q)
  assert b and all(h['_source']['team']=='blue' and int(h['_id'])%2 and h['_source']['pad']==docs[h['_id']]['pad'] for h in b)
  assert all('private_field' not in h['_source'] and h['_source'].get('masked') not in (None,'original') for h in b)
  c.identity=admin
  assert a==search(q)
  print('mixed sizes and restricted',next(iter(q)),len(b),flush=True)
 c.identity=admin
 qs=[c.encode(dict(c.json.loads(q),size=100)) for q in c.queries(False,True)]
 for shape in [False,{'excludes':['x','pad']}]:
  got=c.req('POST','fts/_search?request_cache=false',dict(c.json.loads(qs[0]),_source=shape))[1]['hits']['hits']
  assert len(got)==100 and all(not hit.get('_source') for hit in got)
 print('source disabled and excluded passed',flush=True)
 print('before stress live',c.stats()['native_source_live'],flush=True)
 def send(i):
  conn=c.http.client.HTTPSConnection('127.0.0.1',19200,timeout=30,context=c.ssl.create_default_context(cafile='os/config/root-ca.pem'))
  try:
   conn.request('POST','/fts/_search?request_cache=false',qs[i%8],{'Authorization':admin,'Content-Type':'application/json'})
   if i%3==0:return
   resp=conn.getresponse()
   if i%5==0:time.sleep(.05)
   assert resp.status==200
   assert c.json.loads(resp.read())['hits']==answers[i%8]
  finally:conn.close()
 answers=[c.req('POST','fts/_search?request_cache=false',q)[1]['hits'] for q in qs[:8]]
 time.sleep(.2)
 start=stats()
 with concurrent.futures.ThreadPoolExecutor(6) as pool:list(pool.map(send,range(120)))
 time.sleep(2)
 d=[b-a for a,b in zip(start,stats())]
 print('120 connections incl 40 early closes; materialized/composed/closed',d,flush=True)
 assert d[1]>=80 and d[1]==d[0]
 print('after stress live',c.stats()['native_source_live'],flush=True)
 assert c.stats()['native_source_live']==0
finally:
 c.identity=admin
 for p in reversed(cleanup):c.req('DELETE',p)
