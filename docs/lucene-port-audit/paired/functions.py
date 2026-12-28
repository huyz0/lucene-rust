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
        side='java' if path.startswith('java/') else 'rust'
        t[side+'_remaining']+=len(keys-linked)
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
    fields+=' java_remaining rust_remaining'
    assert all(t['java_remaining']+t['rust_remaining']==t['remaining'] for t in totals.values())
    write('function-progress.tsv','subsystem scope '+fields,([*k,*[t[f] for f in fields.split()]] for k,t in sorted(totals.items())))
    print('Functional map',len(names),'splits',len(rust),'Rust',len(set(refs)-rust),'Java including anchors,',len(set(refs)&queue),'queue IDs, no review credit')

def crosswalk(rows, cited, queue, scans, expand, join, write):
    """Look up older evidence by shared M IDs only. No comparison inferred."""
    by_key=defaultdict(set)
    for r in cited:
        for side in ('java','rust'):
            for k in expand(r[side]):
                by_key[k].add(r['slice'])
    result=[]
    for r in rows:
        sides=[set(expand(r[side])) for side in ('java','rust')]
        js,rs=[set().union(*(by_key[k] for k in keys)) for keys in sides]
        both=js&rs
        # A partial citation can include a caller or enclosing declaration.
        full=[s for s in both if all(s in by_key[k] for keys in sides for k in keys)]
        ks=(sides[0]|sides[1])&queue
        result.append([r['function'],len(ks&scans),len(ks-scans),join(full),
                       join(both-set(full)),join(js-rs),join(rs-js)])
    write('function-slices.tsv','function scanned open full partial java_only rust_only',result)
    print('Slice links',sum(bool(r[3]) for r in result),'full ID sets,',
          sum(not r[3] and bool(r[4]) for r in result),'partial only,',
          sum(not any(r[3:5]) for r in result),'no joint citation. No review credit.')

def upstream(root,read,write,queue,owner,meta,expand,pack,fid):
    """Java-first residuals, independent of Rust-led navigation and never review credit."""
    linked={k for r in read(root/'functions.tsv') for k in expand(r['java'])}
    assigned=set()
    names=set()
    paths=set()
    stats=defaultdict(Counter)
    side=[]
    for k in queue:
        p=owner[k]
        if p.startswith('java/'):
            stats[meta[p]]['queue']+=1
            if k in linked:stats[meta[p]]['forward']+=1
    for r in read(root/'upstream.tsv'):
        name=r['area']
        js,rs=[set(expand(r[key])) for key in ('java','rust')]
        status=r['relation']
        assert None not in r and re.fullmatch('j-[a-z0-9-]+',name) and name not in names and r['basis'].strip(),r
        assert js and js<=queue and not assigned&js and pack(js)==r['java'],r
        assert pack(rs)==r['rust'] and all(owner[k].startswith('crates/') for k in rs),r
        assert status in ('parallel','partial','unresolved') and (rs or status=='unresolved'),r
        p,={owner[k] for k in js}
        assert p.startswith('java/')
        assigned.update(js)
        names.add(name)
        paths.add(p)
        stats[meta[p]][status]+=len(js-linked)
        stats[meta[p]]['overlap']+=len(js&linked)
        side.append([name,fid(p),pack(js-linked),pack(js&linked),','.join(sorted({fid(owner[k]) for k in rs}))])
    left=defaultdict(set)
    for k in queue-linked-assigned:
        p=owner[k]
        if p.startswith('java/'):
            stats[meta[p]]['unassigned']+=1
            left[p].add(k)
    assert not paths.intersection(left),sorted(paths.intersection(left))
    cols='queue forward parallel partial unresolved unassigned overlap'.split()
    assert all(t['queue']==sum(t[x] for x in cols[1:-1]) for t in stats.values())
    write('upstream-links.tsv','area file residual overlap targets',side)
    write('upstream-progress.tsv','subsystem scope '+' '.join(cols),([*key,*[t[c] for c in cols]] for key,t in sorted(stats.items())))
    print('Java-led groups',len(names),'extra IDs',len(assigned-linked),'overlap',len(assigned&linked),'no credit')
