import json, sys
# usage: realtime_security_compare.py RESULT.json  (rt-live: realtime index with unrefreshed writes; rt-ref: same data refreshed)
a=json.load(open(sys.argv[1])); bad=0; n=0
strip=lambda x:[x[0],x[1].replace('"terminated_early": true, ','')]
for k in sorted(a):
    ph,u,op=k.split("|")
    if not op.startswith("rt-live:"): continue
    name=op.split(":",1)[1]
    n+=1
    if strip(a[k])!=strip(a[f"{ph}|{u}|rt-ref:{name}"]):
        bad+=1; print("DIFF",k)
print("compared",n,"diffs",bad)
