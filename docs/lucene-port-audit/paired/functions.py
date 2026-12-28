"""Source-grounded functional splits overlay immutable file ownership."""
from collections import defaultdict, Counter
import re

def build(files, ids, owner, links, meta, queue, scans, scopes, rows, write, expand, pack, fid, join):
    def parse(s, side):
        values=set(expand(s))
        if pack(values)!=s or any(not owner[k].startswith(side) for k in values):
            raise ValueError((side,s))
        return values
    special={}
    for row in scopes:
        assert row['function'] not in special and row['scope'].removesuffix('-context') in ('extension','harness','integration')
        special[row['function']]=row['scope']
    used=defaultdict(set)
    rust=set()
    names=set()
    totals=defaultdict(Counter)
    refs=defaultdict(set)
    for r in rows:
        name=r['function']
        assert name not in names and re.fullmatch('[a-z0-9-]+',name) and r['basis'].strip() and None not in r,r
        names.add(name)
        rs=parse(r['rust'],'crates/')
        js=parse(r['java'],'java/')
        assert rs and not rust&rs,r
        rust.update(rs)
        for k in rs|js:
            used[owner[k]].add(k)
            refs[k].add(name)
        origins={owner[k] for k in rs}
        assert len(origins)==1,r
        src=next(iter(origins))
        if name in special:
            assert bool(js)==special[name].endswith('-context'),name
            totals[meta[src]][special[name]]+=1
        totals[meta[src]]['functions']+=1
        if not js:totals[meta[src]]['no_java']+=1
    assert special.keys()<=names
    affected=set(used)
    for src in list(used):
        if src.startswith('crates/'):
            assert used[src]==ids[src],(src,pack(ids[src]-used[src]))
            affected.update(links[src])
    residual=[]
    for path in sorted(files):
        sub,scope=meta[path]
        t=totals[sub,scope]
        keys=ids[path]&queue
        touched=used.get(path,set())
        linked=keys&touched
        t.update(queue=len(keys),linked=len(linked),remaining=len(keys-linked),
                 scanned_linked=len(linked&scans),shared=sum(len(refs.get(k,()))>1 for k in linked),
                 anchors=len(touched-queue))
        if path in affected:
            residual.append([fid(path),pack(keys-linked),pack(ids[path]-queue-touched),
                             join(n for k in touched for n in refs[k])])
    assert sum(t['queue'] for t in totals.values())==95639
    assert sum(t['linked'] for t in totals.values())==len(set(refs)&queue)
    write('split-remainders.tsv','file unresolved prior_unresolved functions',residual)
    fields='functions no_java queue linked remaining scanned_linked shared anchors extension harness integration extension-context harness-context integration-context'
    write('function-progress.tsv','subsystem scope '+fields,([*k,*[t[f] for f in fields.split()]] for k,t in sorted(totals.items())))
    print('Functional map',len(names),'splits',len(rust),'Rust',len(set(refs)-rust),'Java including anchors,',len(set(refs)&queue),'queue IDs, no review credit')
