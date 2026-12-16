import json, random, urllib.request
U="http://localhost:9250"
def req(m,p,b=None,nd=False):
    r=urllib.request.Request(U+p,data=None if b is None else (b if isinstance(b,str) else json.dumps(b)).encode(),method=m,headers={"Content-Type":"application/x-ndjson" if nd else "application/json"})
    with urllib.request.urlopen(r) as f: return json.loads(f.read())
try: req("DELETE","/big")
except Exception: pass
req("PUT","/big",{"settings":{"number_of_shards":1,"number_of_replicas":0},"mappings":{"properties":{"n":{"type":"integer"},"body":{"type":"text"}}}})
rnd=random.Random(3); words=[''.join(rnd.choice('abcdefghij') for _ in range(rnd.randint(3,9))) for _ in range(500)]
lines=[]
for i in range(3000):
    lines.append(json.dumps({"index":{"_id":str(i)}})); lines.append(json.dumps({"n":i,"body":" ".join(rnd.choice(words) for _ in range(3300))}))
for k in range(0,len(lines),400): req("POST","/big/_bulk","\n".join(lines[k:k+400])+"\n",nd=True)
req("POST","/big/_refresh"); req("POST","/big/_forcemerge?max_num_segments=1"); req("POST","/big/_refresh")
print(req("GET","/big/_stats/store")["_all"]["total"]["store"]["size_in_bytes"])
