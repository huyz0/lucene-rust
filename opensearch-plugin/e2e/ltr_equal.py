"""Learning to rank: the same sltr rescore on a node with accelerated-search and opensearch-ltr (port 9210) and a stock node (9211) must
rank alike, and the plugin node must answer natively (no fallback). Exits non-zero otherwise.

Start the nodes first (single node clusters):
    nodectl.dist("plugin-ltr", keep=["opensearch-custom-codecs", "opensearch-ltr"], zips=[nodectl.latest_zip()], store_key=True)
    nodectl.run("a1", "plugin-ltr", 9210, transport=9310, settings=["cluster.name=ltra", "discovery.type=single-node"])
    nodectl.run("b1", "stock", 9211, transport=9311, settings=["cluster.name=ltrb", "discovery.type=single-node"])
"""
import json, urllib.request, urllib.error, sys, time
def req(port, method, path, body=None):
    data = json.dumps(body).encode() if body is not None else None
    r = urllib.request.Request(f"http://127.0.0.1:{port}{path}", data=data, method=method, headers={"content-type":"application/json"})
    try:
        with urllib.request.urlopen(r, timeout=60) as resp: return resp.status, json.load(resp)
    except urllib.error.HTTPError as e:
        t=e.read().decode()
        try: return e.code, json.loads(t)
        except Exception: return e.code, {"raw":t}
    except Exception as e: return -1, {"error":str(e)}
for port in (9210, 9211):
    for _ in range(90):
        st,o=req(port,"GET","/_cluster/health?wait_for_status=yellow&timeout=2s")
        if st==200: break
        time.sleep(2)
res={}
for name,port in (("plugin",9210),("stock",9211)):
    req(port,"DELETE","/ltr_docs")
    print(name,"init",req(port,"PUT","/_ltr")[0], req(port,"PUT","/_ltr/_featureset/fs",{"featureset":{"features":[{"name":"title_q","params":["kw"],"template_language":"mustache","template":{"match":{"title":"{{kw}}"}}},{"name":"views","params":[],"template_language":"mustache","template":{"function_score":{"query":{"match_all":{}},"field_value_factor":{"field":"views","missing":0}}}}]}})[0])
    st,o=req(port,"POST","/_ltr/_featureset/fs/_createmodel",{"model":{"name":"m1","model":{"type":"model/linear","definition":json.dumps({"title_q":1.0,"views":0.02})}}})
    print(name,"model",st,json.dumps(o)[:120])
    st,o=req(port,"PUT","/ltr_docs",{"settings":{"number_of_shards":2,"number_of_replicas":0,"refresh_interval":-1},"mappings":{"properties":{"title":{"type":"text"},"views":{"type":"integer"}}}})
    lines=[]
    for i in range(300):
        lines.append(json.dumps({"index":{"_id":str(i)}})); lines.append(json.dumps({"title":("rambo first blood" if i%3==0 else "rocky balboa" if i%3==1 else "rambo rocky mix")+f" part{i%7}","views":(i*37)%101}))
    r=urllib.request.Request(f"http://127.0.0.1:{port}/ltr_docs/_bulk?refresh=true",data=("\n".join(lines)+"\n").encode(),method="POST",headers={"content-type":"application/x-ndjson"})
    urllib.request.urlopen(r).read()
    outs=[]
    for body in (
        {"query":{"match":{"title":"rambo"}},"rescore":{"window_size":50,"query":{"rescore_query":{"sltr":{"params":{"kw":"rambo"},"model":"m1"}},"query_weight":0.5,"rescore_query_weight":1.5}},"size":10,"_source":False},
        {"query":{"match":{"title":"rambo rocky"}},"rescore":[{"window_size":40,"query":{"rescore_query":{"sltr":{"params":{"kw":"rocky"},"model":"m1"}}}},{"window_size":20,"query":{"rescore_query":{"match":{"title":"mix"}},"score_mode":"multiply"}}],"size":10,"_source":False},
        {"query":{"match":{"title":"rambo"}},"rescore":{"window_size":50,"query":{"rescore_query":{"sltr":{"params":{"kw":"rambo"},"model":"m1"}}}},"from":5,"size":5,"_source":False},
    ):
        st,o=req(port,"POST","/ltr_docs/_search?request_cache=false",body)
        outs.append((st,[(h["_id"],round(h["_score"],4)) for h in o.get("hits",{}).get("hits",[])] if st==200 else json.dumps(o)[:200]))
    res[name]=outs
    for o in outs: print(name,o[0],str(o[1])[:200])
print("SAME" if res["plugin"]==res["stock"] else "DIFF")
st, o = req(9210, "GET", "/_plugins/accelerated/stats")
fallbacks = o.get("fallbacks", {}) if st == 200 else {}
print("accelerated queries:", o.get("accelerated_queries"), "fallbacks:", fallbacks)
if res["plugin"] != res["stock"] or fallbacks:
    print("[DIFF] sltr rescore differs from stock or fell back")
    sys.exit(1)
