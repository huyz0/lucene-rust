"""Disjoint navigation tiers, never evidence of a paired review."""
from collections import defaultdict, Counter
import re
from citations import SPAN
from slices import aliases

def build(root, owner, queue, scans, meta, read, write, expand, pack, key, cited, fid):
    by_path=defaultdict(list)
    options=defaultdict(set)
    for r in read('coverage.tsv'):
        by_path[r['path']].append((int(r['line']),int(r['end']),key(r['key'])))
    for p in by_path:
        for a in aliases(p):
            options[a].add(p)
    java={k for k,p in owner.items() if p.startswith('java/')}
    tiers={}
    def add(tier,ids):
        for k in ids & queue:tiers.setdefault(k,tier)
    for file,tier in [('functions','split'),('citations','slice')]:
        for r in (cited if file=='citations' else read(root/(file+'.tsv'))):
            js,rs=(set(expand(r[x])) for x in ('java','rust'))
            assert js<=java and not rs&java
            if file=='functions' or js and rs:add(tier,js|rs)
    groups=set()
    records=[]
    direct=set()
    indirect=set()
    for r in read('compact/scan/groups.tsv'):
        label=r['group']
        assert label not in groups
        groups.add(label)
        members=set(expand(r['ids']))
        if members&java and members-java:
            direct.update(members)
            continue
        target_java=not bool(members&java)
        candidates=set()
        for ref in SPAN.finditer(r['refs']):
            name,ranges=ref.groups()
            if name.endswith('.rs' if target_java else '.java'):continue
            stem=re.sub(r'\.(java|rs)$','',name)
            paths=[p for p in options.get(stem,()) if p.startswith('java/')==target_java]
            if len(paths)!=1:continue
            for token in ranges.split(','):
                ends=re.split('[-–]',token)
                lo,hi=int(ends[0]),int(ends[-1])
                if lo<=hi:
                    candidates.update(k for a,b,k in by_path[paths[0]] if a<=hi and b>=lo)
        if candidates:
            assert not members&candidates and (candidates<=java if target_java else not candidates&java)
            indirect.update(members|candidates)
            records.append((pack(members),pack(candidates)))
    add('group',direct)
    add('span',indirect)
    write('span-leads.tsv','members opposite_candidates',records)
    missing=defaultdict(set)
    for k in scans-tiers.keys():missing[owner[k]].add(k)
    write("scan-gaps.tsv","file scanned_without_route",([fid(p),pack(ks)] for p,ks in sorted(missing.items())))
    counts=defaultdict(Counter)
    for k in queue:
        sub,scope=meta[owner[k]]
        t=counts[sub,scope]
        tier=tiers.get(k,'unrouted')
        t[tier]+=1
        if k in scans:t['scanned_'+tier]+=1
    labels='split slice group span unrouted'.split()
    fields=labels+['scanned_'+x for x in labels]
    total=sum(counts.values(),Counter())
    assert sum(total[x] for x in labels)==95639 and sum(total['scanned_'+x] for x in labels)==len(scans)
    write('route-counts.tsv','subsystem scope '+' '.join(fields),([*k,*[t[x] for x in fields]] for k,t in sorted(counts.items())))
    print('Navigation only',*(f'{x}={total[x]}' for x in labels),len(records),'cross-language span leads')
